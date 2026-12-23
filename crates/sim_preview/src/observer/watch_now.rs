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

    for activity in activities(feed) {
        if rooms.len() == 3 || rooms.contains(&activity.room) {
            continue;
        }
        rooms.push(activity.room);
        row(
            Target::Resident(activity.who),
            format!("Live · {}", activity.caption(feed)),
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

/// The same live choices feed both the manual menu and the story camera.
/// Remember the start so a new shift in the same room cannot inherit a caption.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Activity {
    pub who: usize,
    pub room: usize,
    start: u64,
    pub(super) kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Parcel,
    Meal,
    Shift,
    Conversation,
    Care,
    SharedFood,
    FieldWork,
    Ride,
    Service,
}

impl Kind {
    pub(super) fn priority(self) -> u8 {
        match self {
            Self::Ride | Self::Service => 4,
            Self::Care | Self::SharedFood => 3,
            Self::Parcel | Self::FieldWork => 2,
            Self::Conversation => 1,
            Self::Meal | Self::Shift => 0,
        }
    }
}

impl Activity {
    pub fn read(feed: &Feed, who: usize) -> Option<Self> {
        let person = feed.data.people.get(who)?;
        let f = &feed.view;
        let pose = f.poses.get(who)?;
        if !person.is_active()
            || person.machine.is_some()
            || pose.room >= feed.data.rooms.len()
            || !(pose.start..pose.end).contains(&f.minute)
        {
            return None;
        }
        let kind = if f.road_rides.iter().any(|r| r.rider == Some(who)) {
            Kind::Ride
        } else if f
            .services
            .iter()
            .any(|v| v.driver == Some(who) && v.moving_to.is_some())
        {
            Kind::Service
        } else if f
            .parcels
            .iter()
            .any(|p| p.carrier == Some(who) && !p.returning)
        {
            Kind::Parcel
        } else if pose.family_care.is_some()
            || pose.visitor_story.is_some()
            || pose.chisel_lesson.is_some()
            || pose.favor_basket.is_some()
            || (pose.act == Act::Assist && pose.partner.is_some())
        {
            Kind::Care
        } else if pose.plate.is_some_and(|p| p.batch.is_some()) && pose.act == Act::Eat {
            Kind::SharedFood
        } else if pose.voyage.is_some()
            || pose.road_patch.is_some()
            || f.reach_power.repair_activity(who).is_some()
            || f.wastewater.repair_activity(who).is_some()
        {
            Kind::FieldWork
        } else {
            match pose.act {
                Act::Eat if activity::at_table(&feed.data, pose) => Kind::Meal,
                Act::Work if pose.bench.is_some() || pose.duty.is_some() => Kind::Shift,
                Act::Talk if pose.partner.is_some() => Kind::Conversation,
                _ => return None,
            }
        };
        Some(Self {
            who,
            room: pose.room,
            start: pose.start,
            kind,
        })
    }

    pub fn caption(self, feed: &Feed) -> String {
        let d = &feed.data;
        let f = &feed.view;
        if self.kind == Kind::Ride
            && let Some(ride) = f.road_rides.iter().find(|r| r.rider == Some(self.who))
        {
            let destination = &d.rooms[f.poses[self.who].target].name;
            if ride.refueling
                && f.poses[self.who].end.saturating_sub(f.minute) <= sim_core::REFUEL_MINUTES
            {
                return format!("{} is refueling at {destination}", d.people[self.who].name);
            }
            let cargo = if ride.loaded {
                " with a load on the rack"
            } else {
                ""
            };
            return format!(
                "{} is taking the {} to {destination}{cargo}",
                d.people[self.who].name,
                ride.kind.name()
            );
        }
        if self.kind == Kind::Service
            && let Some((task, _)) = crate::services::caption(d, f, self.who)
        {
            return format!(
                "{} is {}",
                d.people[self.who].name,
                task.lines().next().unwrap_or(&task)
            );
        }
        let doing = if self.kind == Kind::Parcel {
            format!("is carrying a parcel through {}", d.rooms[self.room].name)
        } else {
            news::doing(d, &feed.view, self.who)
        };
        format!("{} {doing}", d.people[self.who].name)
    }
}

pub(super) fn activities(feed: &Feed) -> impl Iterator<Item = Activity> {
    let mut groups: [Vec<_>; Kind::Service as usize + 1] = std::array::from_fn(|_| Vec::new());
    for person in feed.data.active_residents() {
        if let Some(activity) = Activity::read(feed, person.id) {
            groups[activity.kind as usize].push(activity);
        }
    }
    let rotation = (feed.view.minute / 30) as usize;
    let count = groups.len();
    groups.rotate_left(rotation % count);
    // Surface short trips while there is still time to see them.
    groups.sort_by_key(|group| {
        !group
            .first()
            .is_some_and(|a| matches!(a.kind, Kind::Ride | Kind::Service))
    });
    // The first round offers a different kind of action at each stop.
    for group in &mut groups {
        if !group.is_empty() {
            let offset = rotation % group.len();
            group.rotate_left(offset);
        }
    }
    let rounds = groups.iter().map(Vec::len).max().unwrap_or(0);
    (0..rounds).flat_map(move |round| {
        groups
            .each_ref()
            .map(|group| group.get(round).copied())
            .into_iter()
            .flatten()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn watch_now_follows_real_riders_and_releases_them_at_arrival() {
        let mut feed = Feed::at(42, 5060);
        let mut sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        sim.advance(5060);
        let mut frame = crate::bridge::Frame::read(&sim, 0);
        let who = feed
            .data
            .active_residents()
            .find(|p| {
                p.machine.is_none()
                    && (frame.poses[p.id].start..frame.poses[p.id].end).contains(&frame.minute)
            })
            .unwrap()
            .id;
        frame.road_rides.clear();
        let room = frame.poses[who].room;
        frame.poses[who].target = room;
        frame.road_rides.push(sim_core::RoadRide {
            rider: Some(who),
            loaded: true,
            ..sim_core::RoadRide::parked(sim_core::RoadRideKind::Atv, room)
        });
        feed.view = Arc::new(frame);
        let ride = activities(&feed).find(|a| a.who == who).unwrap();
        assert_eq!(ride.kind, Kind::Ride);
        let caption = ride.caption(&feed);
        assert!(caption.contains("ATV") && caption.contains("rack"));
        assert!(caption.contains(&feed.data.rooms[room].name));
        let frame = Arc::get_mut(&mut feed.view).unwrap();
        frame.road_rides[0].rider = None;
        assert_ne!(Activity::read(&feed, who), Some(ride));
    }
}
