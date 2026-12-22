//! A short, read-only list drawn from the same frame as the island.
use super::{director, news};
use crate::{activity, bridge::Feed, finder::Target};
use bevy_egui::egui;
use sim_core::{Act, Event, Payload};

type StoryLink<'a> = ((bool, u8, u64), &'a Event, Target, usize);

pub(crate) fn links(ui: &mut egui::Ui, feed: &Feed) -> Option<Target> {
    let mut next = None;
    let mut empty = true;
    visit(feed, |target, caption, hover| {
        empty = false;
        let mut link = ui.link(caption);
        if let Some(hover) = hover {
            link = link.on_hover_text(hover);
        }
        if link.clicked() {
            next = Some(target);
        }
    });
    if empty {
        ui.weak("Nothing to watch here right now.");
    }
    next
}

pub(crate) fn first(feed: &Feed) -> Option<Target> {
    let mut first = None;
    visit(feed, |target, _, _| {
        first.get_or_insert(target);
    });
    first
}

fn visit(feed: &Feed, mut row: impl FnMut(Target, String, Option<String>)) {
    let (d, frame) = (&feed.data, &feed.view);
    let mut rooms = Vec::new();
    let mut live_story: Option<StoryLink<'_>> = None;
    let mut recent_story: Option<StoryLink<'_>> = None;
    for event in director::story_candidates(frame) {
        let (cue, subject) = director::story_subject(feed, event);
        let live = cue.live
            && !(event.kind == "home" && matches!(event.payload, Payload::BoatAssist { .. }));
        let target = match (live, subject) {
            (true, director::Subject::Resident(who)) => Target::Resident(who),
            (true, director::Subject::Site(room)) => Target::Place(room),
            (false, _) => Target::Place(news::place(event)),
        };
        let room = match target {
            Target::Resident(who) => frame.poses.get(who).map(|pose| pose.room),
            Target::Place(room) => Some(room),
        };
        let Some(room) = room.filter(|room| *room < d.rooms.len()) else {
            continue;
        };
        let rank = director::rank(cue);
        let slot = if live {
            &mut live_story
        } else if frame
            .minute
            .checked_sub(event.time)
            .is_some_and(|age| age <= 90)
        {
            &mut recent_story
        } else {
            continue;
        };
        if slot.as_ref().is_none_or(|(old, ..)| rank > *old) {
            *slot = Some((rank, event, target, room));
        }
    }

    if let Some((_, event, target, room)) = live_story {
        rooms.push(room);
        let caption = match target {
            Target::Resident(who) => {
                format!("{} {}", d.people[who].name, news::doing(d, frame, who))
            }
            Target::Place(_) => news::sentence(d, event, &frame.vessels),
        };
        row(target, format!("Live · {caption}"), None);
    }

    // Offer one of each activity, rotating among eligible subjects every half
    // hour of island time. Every row is still checked against the current frame.
    let mut routines = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    for person in d.active_residents().filter(|p| p.machine.is_none()) {
        let who = person.id;
        let Some(pose) = frame.poses.get(who) else {
            continue;
        };
        if frame.minute < pose.start || frame.minute >= pose.end {
            continue;
        }
        let kind = if frame
            .parcels
            .iter()
            .any(|parcel| parcel.carrier == Some(who) && !parcel.returning)
        {
            0
        } else {
            match pose.act {
                Act::Eat if activity::at_table(d, pose) => 1,
                Act::Work if pose.bench.is_some() || pose.duty.is_some() => 2,
                Act::Talk if pose.partner.is_some() => 3,
                _ => continue,
            }
        };
        routines[kind].push((who, pose.room));
    }
    let rotation = (frame.minute / 30) as usize;
    for index in 0..routines.len() {
        let kind = (rotation + index) % routines.len();
        let candidates = &routines[kind];
        if candidates.is_empty() || rooms.len() == 3 {
            continue;
        }
        let offset = rotation % candidates.len();
        let Some(&(who, room)) = candidates[offset..]
            .iter()
            .chain(&candidates[..offset])
            .find(|(_, room)| !rooms.contains(room))
        else {
            continue;
        };
        rooms.push(room);
        let doing = if kind == 0 {
            format!("is carrying a parcel through {}", d.rooms[room].name)
        } else {
            news::doing(d, frame, who)
        };
        row(
            Target::Resident(who),
            format!("Live · {} {doing}", d.people[who].name),
            None,
        );
    }

    if let Some((_, event, target, room)) =
        recent_story.filter(|(_, _, _, room)| !rooms.contains(room))
    {
        let caption = news::sentence(d, event, &frame.vessels);
        row(
            target,
            format!("Recent · {caption}"),
            Some(format!("See {} as it looks now", d.rooms[room].name)),
        );
    }
}
