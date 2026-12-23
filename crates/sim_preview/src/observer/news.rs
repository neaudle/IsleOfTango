//! News reads the same newest-first events as the Log. Keep the original event
//! for navigation, even when the sentence starts with the person who replied.
use sim_core::{Act, Catch, Content, Event, Payload};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Section {
    Highlights,
    Arrivals,
    Local,
}

pub(super) fn filter_stories(
    events: &[Event],
    filter: Option<Section>,
    hidden: impl Fn(&Event) -> bool,
) -> impl Iterator<Item = (Section, &Event)> {
    stories_for(events, filter, hidden, usize::MAX).into_iter()
}

fn intent(e: &Event) -> &str {
    match &e.payload {
        Payload::Exchange { intent, .. } => intent,
        // Refusals carry Failure, with just the proposed intent in detail.
        Payload::Failure if e.kind == "declined" => e.detail.split('|').next().unwrap_or(""),
        _ => "",
    }
}

pub(crate) fn witnessed_return(event: &Event) -> bool {
    matches!(
        event.payload,
        Payload::LostFound {
            moment: sim_core::FindMoment::Returned,
            ..
        }
    ) && event
        .links
        .iter()
        .any(|cause| cause.why == sim_core::causes::Why::Witnessed)
}

pub(super) fn place(event: &Event) -> usize {
    if let Some(room) = super::travel_story::site(event) {
        return room;
    }
    match event.payload {
        Payload::Decision(ref plan) => plan.to,
        Payload::GridPower { site, .. } => site,
        Payload::FerryService { ferry, .. } => ferry,
        Payload::Wastewater { room }
        | Payload::AirService { room }
        | Payload::FlashFlood { room, .. } => room,
        Payload::Thanks { venue, .. } => venue,
        Payload::Welcome { venue, .. } => venue,
        Payload::Trend { room, .. } => room,
        Payload::FeederRepair { workshop, .. }
            if matches!(
                event.kind.as_str(),
                "changed shift" | "work resumed" | "restored"
            ) =>
        {
            workshop
        }
        Payload::FeederRepair { site, .. } => site,
        Payload::Deliver { to, .. } | Payload::Supply { to, .. } | Payload::Freight { to, .. } => {
            to
        }
        Payload::Haul { destination, .. } if event.system == "construction" => destination,
        Payload::BoatAssist { water, .. } if event.kind != "home" => water,
        // A feast cookout is told where it is kept: the Hall yard, or the
        // café it moved into. A favor or next-day call is told where it happened.
        Payload::Potluck { venue, .. }
            if !matches!(
                event.kind.as_str(),
                "returned favor" | "called on" | "asked to co-host"
            ) =>
        {
            venue
        }
        // A birthday supper is told at its table; a gift shown later, at home.
        Payload::BirthdayParty { venue, .. } => venue,
        _ => event.room,
    }
}

/// The two honest ways to show a headline: the place it was recorded, as that
/// place looks now, and a resident from the story, as they are now. Neither is
/// a replay. `live` names the resident only while the story's own action is
/// still under way (the help being shared, the boat call being answered).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Angles {
    pub then: Option<usize>,
    pub now: Option<usize>,
    pub other: Option<usize>,
    pub live: bool,
}

/// The resident a story is about: the one helped, rescued or stranded, rather
/// than whoever happened to start the exchange.
fn story_subject(e: &Event) -> usize {
    match &e.payload {
        Payload::BoatAssist { occupant, .. } => *occupant,
        Payload::Exchange { aid: Some(aid), .. } => aid.recipient,
        Payload::HarborHelp { stranded, .. } => *stranded,
        _ => e.actor,
    }
}

pub(super) fn angles(d: &Content, frame: &crate::bridge::Frame, e: &Event) -> Angles {
    let present = |i: &usize| *i < d.people.len() && *i < frame.poses.len();
    let then = Some(place(e)).filter(|&room| room < d.rooms.len());
    let named = [Some(story_subject(e)), Some(e.actor), e.peer];
    // Live detection reads the payload's residents, so it needs them all.
    let live = if e.system == "clinic"
        && matches!(
            e.kind.as_str(),
            "rider call" | "rider response" | "rider transfer"
        )
        && frame
            .poses
            .get(e.actor)
            .is_some_and(|pose| pose.roadside_position.is_some())
    {
        Some(e.actor)
    } else if named.iter().flatten().all(present) {
        super::director::live_resident(frame, e).filter(present)
    } else {
        None
    };
    let mut people = live.into_iter().chain(named.into_iter().flatten());
    let now = people.by_ref().find(present);
    let other = people.find(|i| present(i) && Some(*i) != now);
    Angles {
        then,
        now,
        other,
        live: live.is_some(),
    }
}

/// What a resident is doing in this frame, as a short phrase after their name.
pub(crate) fn doing(d: &Content, frame: &crate::bridge::Frame, who: usize) -> String {
    let Some(pose) = frame.poses.get(who) else {
        return "is not on the island".into();
    };
    if let Some((visitor, room, slot)) = pose.visitor_story {
        let place = &d.rooms[room].name;
        return if slot == 0 {
            format!("is telling their ferry story at {place}")
        } else {
            format!("is listening to {} at {place}", d.people[visitor].name)
        };
    }
    if let Some(activity) = frame
        .reach_power
        .repair_activity(who)
        .or_else(|| frame.reach_power.kitchen_activity(who))
        .or_else(|| frame.wastewater.repair_activity(who))
    {
        return format!("is {activity}");
    }
    if let Some(activity) = frame.gangway_activity(who) {
        return format!("is {activity}");
    }
    if let Some((task, _)) =
        crate::parcels::caption(d, frame, who).or_else(|| crate::freight::caption(d, frame, who))
    {
        return format!("is {task}");
    }
    if let Some(caption) = crate::wildlife::outing(d, frame, who) {
        return format!("is {caption}");
    }
    // Out in a boat, News says what the hull and its caption show.
    if let Some(voyage) = pose.voyage {
        let caption = frame.voyage_caption(d, &voyage);
        let mut chars = caption.chars();
        let first = chars.next().map(|c| c.to_lowercase().collect::<String>());
        return format!("is {}{}", first.unwrap_or_default(), chars.as_str());
    }
    if let Some(t) = &frame.birthday
        && t.venue == pose.room
        && t.arrived.contains(&who)
    {
        let whose = if t.celebrant == who {
            "their own".to_string()
        } else {
            format!("{}'s", d.people[t.celebrant].name)
        };
        let table = &d.rooms[pose.room].name;
        return if t.held {
            format!("is at {whose} birthday supper at the {table} table")
        } else {
            format!("is waiting at the {table} for {whose} birthday supper")
        };
    }
    if pose.potluck_place.is_some() && frame.potluck_fire == Some(pose.room) {
        return format!(
            "is sharing supper by the fire at {}",
            d.rooms[pose.room].name
        );
    }
    if let Some(child) = pose.family_care {
        return format!("is caring for {} at home", d.people[child].name);
    }
    if d.people[who].born_at.is_some() {
        let activity = match pose.act {
            Act::Personal => "is playing on the floor",
            Act::Rest => "is awake on the floor",
            _ => "is resting in bed",
        };
        return format!("{activity} at {}", d.rooms[pose.room].name);
    }
    if let Some(exercise) = pose.exercise {
        return match exercise {
            sim_core::exercise::Exercise::Run => "is running the ridge path",
            sim_core::exercise::Exercise::Workout => "is doing squats at Hill path",
        }
        .into();
    }
    if let Some(patch) = pose.road_patch {
        if patch.working() {
            return "is patching the worn road with basalt".into();
        }
        if patch.load().is_some() {
            return "is carrying basalt to the worn road".into();
        }
    }
    let room = |r: usize| d.rooms.get(r).map_or("somewhere unrecorded", |r| &r.name);
    if pose.act == Act::Eat
        && let Some(item) = pose.eating.and_then(|id| d.items.get(id))
    {
        return format!("is eating {} at {}", item.name, room(pose.room));
    }
    if let Some((item, returning)) = pose.favor_basket {
        let goods = &d.items[item].name;
        return if returning {
            format!("is taking {goods} home again")
        } else {
            format!("is bringing {goods} to repay a cookout supper")
        };
    }
    let partner = pose
        .partner
        .filter(|&p| p != who)
        .and_then(|p| d.people.get(p))
        .map(|p| p.name.as_str());
    // Only a real consignment in the store gives a pose the freight duty.
    let stacking = matches!(pose.act, Act::Work | Act::Assist)
        && pose
            .duty
            .is_some_and(|k| d.duties[k].key == "kitt-store-freight");
    let tool = pose.tool_caption(d);
    let what = match (pose.act, partner) {
        (Act::Travel, _) => return format!("is on the way to {}", room(pose.dest)),
        (Act::Assist, Some(p)) if stacking => format!("is stacking ferry freight with {p}"),
        (Act::Work, _) if stacking => "is stacking ferry freight".into(),
        (Act::Work, _) if pose.duty.is_some() && !tool.is_empty() => {
            format!("is {}", d.duties[pose.duty.unwrap()].name.to_lowercase())
        }
        (Act::Assist, Some(p)) => format!("is helping {p}"),
        (Act::Talk, Some(p)) => format!("is talking with {p}"),
        (act, _) => match act {
            Act::Sleep => "is asleep",
            Act::Wake => "is waking up",
            Act::Work => "is working",
            Act::Assist => "is helping out",
            Act::Eat => "is eating",
            Act::Talk => "is talking",
            Act::Personal => "is at a pastime",
            Act::Rest => "is resting",
            Act::Wait => "is waiting",
            Act::Service => match pose.icon_charge_caption {
                Some("Charging") => "is charging",
                Some("Docked · waiting for power") => "is docked and waiting for power",
                _ => "is docked for service",
            },
            Act::MendBoat => "is mending a skiff",
            Act::Fetch | Act::Supply => "is on an errand",
            Act::Travel => "is travelling",
        }
        .to_string(),
    };
    format!("{what}{tool} at {}", room(pose.room))
}

/// Collapse retries and alternate wordings of the same help within a scene.
/// The newest event still carries its original ID and links in the Log.
pub(super) fn repeat(a: &Event, b: &Event) -> bool {
    if a.id == b.id {
        return true;
    }
    if matches!((&a.payload, &b.payload),
        (Payload::BoatAssist { incident: a, .. }, Payload::BoatAssist { incident: b, .. }) if a == b)
    {
        return true;
    }
    if a.room != b.room || a.time.abs_diff(b.time) > 45 {
        return false;
    }
    match (&a.payload, &b.payload) {
        (Payload::HarborHelp { stranded: a, .. }, Payload::HarborHelp { stranded: b, .. }) => {
            a == b
        }
        (Payload::Exchange { aid: Some(a), .. }, Payload::Exchange { aid: Some(b), .. }) => {
            (a.helper, a.recipient, a.repayment) == (b.helper, b.recipient, b.repayment)
        }
        _ => {
            matches!(intent(a), "offer help" | "request help")
                && intent(a) == intent(b)
                && a.kind == b.kind
                && (a.actor, a.peer, &a.detail) == (b.actor, b.peer, &b.detail)
        }
    }
}

pub(super) fn favor_origin<'a>(events: &'a [Event], choice: &Event) -> Option<&'a Event> {
    crate::why::favor_origin(choice, |id| {
        events
            .binary_search_by_key(&std::cmp::Reverse(id), |event| std::cmp::Reverse(event.id))
            .ok()
            .map(|index| &events[index])
    })
}

/// The plate of a dish both residents love that a bonfire invitation
/// remembers, while that supper is still in the feed. The sim links the
/// invitation to the "ate" event of the shared plate as one of its causes.
pub(super) fn shared_plate<'a>(events: &'a [Event], e: &Event) -> Option<&'a Event> {
    if e.system != "potluck" || e.kind != "invited" {
        return None;
    }
    e.parents.iter().find_map(|&id| {
        events
            .binary_search_by_key(&std::cmp::Reverse(id), |event| std::cmp::Reverse(event.id))
            .ok()
            .map(|index| &events[index])
            .filter(|p| p.system == "potluck" && p.kind == "ate")
    })
}

fn find(events: &[Event], id: u64) -> Option<&Event> {
    events
        .binary_search_by_key(&std::cmp::Reverse(id), |event| std::cmp::Reverse(event.id))
        .ok()
        .map(|index| &events[index])
}

/// The rescue a thanks bonfire answered, while it is still in the feed: the
/// sim names the rescue in the thanks event's payload and as a cause.
pub(super) fn thanked_rescue<'a>(events: &'a [Event], e: &Event) -> Option<&'a Event> {
    match e.payload {
        Payload::Thanks { act, .. } => find(events, act),
        // Only a thanks invitation names the helper as its peer and the
        // rescue's closing event as a cause.
        _ if e.system == "potluck" && e.kind == "invited" && e.peer.is_some() => e
            .parents
            .iter()
            .filter_map(|&id| find(events, id))
            .find(|p| {
                let helper = match (p.system.as_str(), p.kind.as_str()) {
                    ("boat-assist", "repaired") => Some(p.actor),
                    (sim_core::swimming::OFFER, "ashore") => p.peer,
                    _ => None,
                };
                helper.is_some() && helper == e.peer
            }),
        _ => None,
    }
}

/// The supper an older resident shared that a later visit or favour goes
/// back to, while it is in the feed. A visit back names the supper as its
/// cause; a favour returned names it as the help's origin.
pub(super) fn welcome_supper<'a>(events: &'a [Event], e: &Event) -> Option<&'a Event> {
    let supper = |id: u64| find(events, id).filter(|o| o.system == "welcome" && o.kind == "supper");
    match &e.payload {
        Payload::Welcome { .. } if e.kind != "supper" => {
            e.parents.iter().find_map(|&id| supper(id))
        }
        Payload::Exchange { aid: Some(aid), .. }
            if e.system == "social" && e.kind == "accepted" && aid.repayment =>
        {
            supper(aid.origin?)
        }
        _ => None,
    }
}

/// The talk where a resident first saw the neckerchief they took up, or the
/// cut a folded one goes back to, while it is in the feed.
pub(super) fn trend_origin<'a>(events: &'a [Event], e: &Event) -> Option<&'a Event> {
    if e.system != "trend" || !matches!(e.kind.as_str(), "took up" | "folded" | "passed") {
        return None;
    }
    e.parents.first().and_then(|&id| find(events, id))
}

/// The raised cup a favor repaid goes back to, while it is in the feed: the
/// host owed the helper from that bonfire, and the sim names it as the
/// help's origin.
pub(super) fn thanks_returned<'a>(events: &'a [Event], e: &Event) -> Option<&'a Event> {
    let Payload::Exchange { aid: Some(aid), .. } = &e.payload else {
        return None;
    };
    if e.system != "social" || e.kind != "accepted" || !aid.repayment {
        return None;
    }
    find(events, aid.origin?).filter(|o| o.system == "thanks" && o.kind == "raised a cup")
}

pub(crate) fn cooked_with_favor(e: &Event) -> bool {
    e.system == "chore"
        && e.kind == "begin"
        && e.links
            .iter()
            .any(|link| link.why == sim_core::causes::Why::Custody)
}

pub(crate) fn turning_point(e: &Event) -> bool {
    matches!(
        e.payload,
        Payload::Amends { .. }
            | Payload::Friends { .. }
            | Payload::Quarrel { .. }
            | Payload::Gift { .. }
            | Payload::Urged { .. }
    )
}

/// Match actual parent IDs, never two events merely close in time or space.
pub(super) fn lead_in<'a>(events: &'a [Event], e: &Event) -> Option<&'a Event> {
    if !turning_point(e) && !matches!(e.payload, Payload::Exchange { aid: Some(_), .. }) {
        return None;
    }
    e.parents
        .iter()
        .filter_map(|id| events.iter().find(|old| old.id == *id && old.id < e.id))
        .filter(|old| {
            turning_point(old) || matches!(old.payload, Payload::Exchange { aid: Some(_), .. })
        })
        .max_by_key(|old| (turning_point(old), old.id))
}

pub(super) fn stories(events: &[Event]) -> Vec<(Section, &Event)> {
    stories_for(events, None, |_| false, 40)
}

fn stories_for(
    events: &[Event],
    filter: Option<Section>,
    hidden: impl Fn(&Event) -> bool,
    limit: usize,
) -> Vec<(Section, &Event)> {
    use Section::*;
    let mut rows = Vec::new();
    let mut pairs = HashSet::new();
    let mut folded = HashSet::new();
    let mut rough_seas = HashSet::new();
    let mut boat_incidents = HashSet::new();
    let mut cookouts = HashSet::new();
    let mut storm_stages = HashSet::new();
    for e in events {
        if hidden(e) || folded.contains(&e.id) {
            continue;
        }
        if e.system == "potluck" {
            // A notice becomes the supper headline once it happens. An
            // interruption and an actual favor repaid can each add one row.
            let step = match e.kind.as_str() {
                "invited" | "served" | "postponed" => 0,
                "interrupted" => 1,
                "returned favor" => 2,
                // The day after a feast: the host's visit and the co-op's short counter.
                "called on" | "asked to co-host" => 3,
                "counter short" => 4,
                // The host back in the Hall yard raking out the ashes.
                "cleared yard" => 5,
                _ => continue,
            };
            if !cookouts.insert((e.time / 1440, step)) {
                continue;
            }
        }
        if let Payload::BoatAssist { incident, .. } = e.payload
            && !boat_incidents.insert(incident)
        {
            continue;
        }
        if boat_incidents.contains(&e.id) {
            continue;
        }
        let section = match (e.system.as_str(), e.kind.as_str()) {
            ("utility", "choose") if favor_origin(events, e).is_some() => Highlights,
            // A rescue's helper thanked at a bonfire, a thanks that never
            // found its guest, and the favor the host later returned.
            ("thanks", "raised a cup" | "missed") => Highlights,
            ("thanks", _) => Local,
            // A neighbour coming back to an older resident who fed them,
            // and the favour returned for it, lead; the supper itself and
            // the knocks at the door stay quiet local news.
            ("welcome", "checked in") => Highlights,
            ("welcome", _) => Local,
            // An island fashion: the first one cut, and the first time it
            // reaches another settlement, lead. Each ordinary uptake and each
            // one folded away is local; a resident passing on it stays in
            // their own thread and inspector, so News is not a list of noes.
            ("trend", "started") => Highlights,
            ("trend", "took up") if e.detail.contains(" is the first from ") => Highlights,
            ("trend", "took up" | "folded") => Local,
            ("trend", _) => continue,
            ("social", "accepted") if welcome_supper(events, e).is_some() => Highlights,
            ("tourist", "stopped for ferry story" | "heard visitor again") => Local,
            ("social", _) if turning_point(e) => Highlights,
            ("social", "accepted") if matches!(e.payload, Payload::Exchange { aid:Some(_), .. })
                && lead_in(events,e).is_some() => Highlights,
            ("social", "accepted") if thanks_returned(events, e).is_some() => Highlights,
            ("social", "accepted" | "declined") => match intent(e) {
                "make amends" => Highlights,
                "request help"
                    if e.kind == "accepted"
                        && e.detail.starts_with("request help about repairing ") =>
                {
                    Highlights
                }
                "offer help" | "request help" => continue,
                action => {
                    let p = e.peer.unwrap_or(e.actor);
                    if !pairs.insert((p.min(e.actor), p.max(e.actor), action)) {
                        continue;
                    }
                    Local
                }
            },
            ("chore", "begin") if cooked_with_favor(e) => Highlights,
            ("potluck", _)
            | ("family", "birth" | "made plans")
            // A courtship is news when it starts and when the two first meet
            // for an evening. Later evenings and refusals stay in the Log.
            | ("romance", "mutual interest" | "first evening")
            | ("birthday", "invited" | "held" | "missed" | "called off" | "remembered")
            | (
                "visit",
                "meeting planned" | "departed" | "ferry" | "welcomed" | "rescheduled" | "invited"
                | "lapsed",
            ) => Highlights,
            ("visit", "arrived") => Arrivals,
            ("construction", "requested" | "stage" | "frame" | "open") => Highlights,
            ("ferry", "out of service" | "waiting for part" | "installing" | "restored" | "changed plans" | "turned back" | "went around") => Highlights,
            // A store hand starting a stack alone is local; a neighbour
            // joining it and the two finishing it are the story.
            ("freight", "stacking") => Local,
            (
                "housing" | "freight" | "cart-assembly" | "cart-method" | "hunting" | "power"
                | "wastewater" | "flood" | "ford",
                _,
            )
            | ("nature", "observed" | "missed sighting") => Highlights,
            (sim_core::target_range::OFFER, "finished") => Highlights,
            (sim_core::field_game::OFFER, "won" | "draw" | "canceled" | "practice") => Highlights,
            ("supply", "drive")
            | (sim_core::table_game::OFFER, "won" | "draw" | "unfinished" | "changed plans") => {
                Highlights
            }
            ("weather", _) if matches!(e.payload, Payload::Surge { .. }) => Highlights,
            ("weather", "forecast" | "damage" | "aftermath") => {
                let Payload::Weather { starts, ends, .. } = e.payload else {
                    continue;
                };
                if (e.kind == "aftermath" && e.time < ends)
                    || !storm_stages.insert((starts, e.kind.as_str()))
                {
                    continue;
                }
                Highlights
            }
            // The ridge line's side of a gale, so a repair meeting's choice can
            // be followed in News to the service it reopened first.
            ("transport", "line_down" | "works_dispatched" | "line_restored") => Highlights,
            // Booking and taking the ordinary shuttle are routine travel
            // progress, not island-wide headlines. Keep them in Around town;
            // actual delays, turn-backs, incidents and people needing help
            // remain Highlights. A normal arrival stays findable with arrivals.
            ("air service", "booked" | "set off" | "boarded") => Local,
            ("air service", "arrived") => Arrivals,
            ("air service", _) => Highlights,
            ("weather", "ferry outlook") => Local,
            ("wash house", _) | ("work", "tool duty") => Local,
            ("home", "room taken" | "wash deferred" | "wash started" | "wash finished") => Local,
            ("work", _) if matches!(e.payload, Payload::SecondTrade { .. }) => Highlights,
            ("lost", "asked" | "set down") => Local,
            // A lone report is local; a case's steps and a weak lead are news.
            ("inquiry", "reported missing") => Local,
            ("inquiry", _) => Highlights,
            (sim_core::swimming::OFFER, "entered") => Local,
            (sim_core::swimming::OFFER, _)
            | (
                "clinic",
                "shore transfer"
                | "rider call"
                | "rider response"
                | "rider transfer"
                | "rider waiting ended"
                | "seen"
                | "resting"
                | "follow-up"
                | "delayed",
            ) => Highlights,
            ("lost" | "harbor-help" | "boat-assist", _)
            | ("production", "preserved catch" | "cured kelp" | "curing delayed" | "smoked fish")
            | ("resources", "landed catch" | "could not launch") => Highlights,
            ("social", "quarrel" | "feud" | "care" | "stranded")
            | ("skills", "demonstrated" | "practiced" | "learned")
            | ("health", "ill")
            | ("vessel", "fault")
            | ("work", "dark")
            | ("sledge-refit", "handoff" | "resume" | "fit" | "deliver")
            | ("postcard" | "supply", "deliver") => Highlights,
            ("parcel", "round") if matches!(e.payload, Payload::Freight { .. }) => Highlights,
            // A told grounding and the repair that answered it.
            ("social", "harbor account") => Highlights,
            ("social", "shared supper") => Local,
            ("vessel", "mend")
                if matches!(e.payload, Payload::Mend { .. }) && !e.parents.is_empty() =>
            {
                Highlights
            }
            ("resources", "rough_seas") => {
                if !rough_seas.insert(e.room) {
                    continue;
                }
                Highlights
            }
            ("resources", _) | ("items", "crafted") | (_, "repair" | "Repair") => Local,
            _ => continue,
        };
        if filter.is_some_and(|wanted| wanted != section) {
            continue;
        }
        if section == Highlights && rows.iter().any(|&(_, prior)| repeat(e, prior)) {
            continue;
        }
        if turning_point(e) {
            for &id in &e.parents {
                if events.iter().any(|p| {
                    p.id == id
                        && p.time == e.time
                        && (intent(p) == "make amends" || turning_point(p))
                }) {
                    folded.insert(id);
                }
            }
        }
        rows.push((section, e));
    }
    rows.sort_by_key(|(section, event)| {
        let ferry_status =
            event.system == "ferry" && matches!(event.kind.as_str(), "out of service" | "restored");
        (
            *section,
            event.system != "boat-assist",
            !ferry_status,
            !turning_point(event),
        )
    });
    rows.truncate(limit);
    rows
}

/// The visit story either side of `e`: the earlier invitation or welcome it
/// answers, and the later invitation or return welcome that answered it. Both
/// come from the kernel's cause links, never from names or minutes.
pub(super) fn visit_links<'a>(
    events: &'a [Event],
    e: &Event,
) -> (Option<&'a Event>, Option<&'a Event>) {
    if e.system != "visit" {
        return (None, None);
    }
    let linked =
        |x: &Event| x.system == "visit" && matches!(x.kind.as_str(), "invited" | "welcomed");
    let cause = events
        .iter()
        .find(|x| linked(x) && x.id != e.id && e.parents.contains(&x.id));
    let answer = matches!(e.kind.as_str(), "invited" | "welcomed")
        .then(|| {
            events
                .iter()
                .filter(|x| linked(x) && x.kind != e.kind && x.parents.contains(&e.id))
                .min_by_key(|x| x.id)
        })
        .flatten();
    (cause, answer)
}

pub(super) fn clinic_links<'a>(
    events: &'a [Event],
    e: &Event,
) -> (Option<&'a Event>, Option<&'a Event>) {
    if e.system != "clinic" {
        return (None, None);
    }
    let related = |other: &&Event| other.system == "clinic" && other.actor == e.actor;
    let cause = events
        .iter()
        .filter(related)
        .find(|other| e.parents.contains(&other.id));
    let answer = events
        .iter()
        .filter(related)
        .filter(|other| other.parents.contains(&e.id))
        .min_by_key(|other| other.id);
    (cause, answer)
}

fn exchange(e: &Event, a: &str, b: &str) -> String {
    let action = intent(e);
    if e.kind == "declined" {
        return match action {
            "request help" => format!("{b} declined {a}’s request for help."),
            "offer help" => format!("{b} declined {a}’s offer to help."),
            "make amends" | "apologize" => format!("{b} turned down {a}’s apology."),
            "disagree" => format!("{b} declined to debate with {a}."),
            "chat" | "greet" | "question" | "complain" | "appreciate" => {
                format!("{b} declined to talk with {a}.")
            }
            "keep away" => format!("{a} kept away from {b}."),
            _ => format!("{b} said no to {a}."),
        };
    }
    // The topic is a task in the infinitive, except for workshop requests.
    let task = e
        .detail
        .split('|')
        .next()
        .unwrap_or("")
        .strip_prefix(action)
        .and_then(|s| s.strip_prefix(" about "))
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let topic = |prefix: &str| task.map(|t| format!("{prefix}{t}")).unwrap_or_default();
    // Old saves can still contain a roster task attached to a generic
    // offer. Only a system that recorded a concrete action may name it.
    let ordinary_favor = matches!(&e.payload, Payload::Exchange { aid: Some(aid), .. }
        if aid.relief != 0 || matches!(action, "offer help")
            || !task.is_some_and(|t| t.starts_with("repairing ")));
    match action {
        "request help" if ordinary_favor => format!("{b} agreed to help {a}."),
        "offer help" if ordinary_favor => format!("{b} accepted {a}’s offer to help."),
        "request help" => match task {
            Some(t) => {
                if let Some(tool) = t.strip_prefix("repairing ") {
                    format!("{b} agreed to help {a} repair {tool}.")
                } else {
                    format!("{b} agreed to help {a} {t}.")
                }
            }
            None => format!("{b} agreed to help {a}."),
        },
        "offer help" => format!("{b} accepted {a}’s offer to help{}.", topic(" ")),
        "disagree" => format!("{a} and {b} disagreed{}.", topic(" over how to ")),
        "greet" => format!("{a} greeted {b}."),
        "chat" => format!("{a} and {b} chatted{}.", topic(" about how to ")),
        "question" => format!("{a} asked {b}{}.", topic(" how to ")),
        "complain" => format!("{a} shared a complaint with {b}."),
        "appreciate" => format!("{a} thanked {b}."),
        "apologize" | "make amends" => format!("{b} accepted {a}’s apology."),
        _ => format!("{b} said yes to {a}."),
    }
}

pub(crate) fn sentence(d: &Content, e: &Event, vessels: &[sim_core::ThingRecord]) -> String {
    if e.system == "tourist" || matches!(e.payload, Payload::Weather { .. }) {
        return e.detail.clone();
    }
    // An inquiry step says what kind of knowledge it is - a claim, a
    // witness, a sighting or a conclusion - so a weak lead never reads as proof.
    if let Payload::Inquiry { step, .. } = &e.payload {
        return format!("{}: {}.", step.evidence().label(), e.detail);
    }
    let a = d.people.get(e.actor).map_or("Someone", |p| p.name.as_str());
    let peer = e
        .peer
        .and_then(|p| d.people.get(p))
        .map(|p| p.name.as_str());
    if let Payload::Decision(plan) = &e.payload
        && let (Some(person), Some(room)) = (
            plan.peer.and_then(|who| d.people.get(who)),
            d.rooms.get(plan.to),
        )
    {
        return format!(
            "{a} chose to head to {} to look for {}.",
            room.name, person.name
        );
    }
    // A haul made out on the water, as the kernel recorded it.
    if let Some(catch) = Catch::of(d, e) {
        let location = catch
            .boat
            .and_then(|serial| vessels.iter().find(|boat| boat.serial == serial))
            .map_or_else(
                || format!("at {}", d.rooms[catch.water].name),
                |boat| format!("aboard {}", boat.name),
            );
        return format!(
            "{a} caught {} kg of {} {location}.",
            catch.kg, d.resources[catch.resource].name
        );
    }
    if cooked_with_favor(e) {
        return e.detail.clone();
    }
    match (e.system.as_str(), e.kind.as_str(), peer) {
        (
            "potluck" | "birthday" | "visit" | "harbor-help" | "boat-assist" | "hunting" | "power"
            | "wastewater" | "flood" | "ford" | "family" | "ferry" | "thanks" | "welcome" | "trend",
            _,
            _,
        )
        | (sim_core::swimming::OFFER | "clinic" | "air service", _, _)
        | ("resources", "landed catch" | "could not launch" | "rough_seas", _)
        | ("nature", "observed" | "missed sighting", _)
        | ("weather", "ferry outlook", _)
        | ("wash house", _, _)
        | (
            sim_core::table_game::OFFER
            | sim_core::field_game::OFFER
            | sim_core::target_range::OFFER,
            _,
            _,
        ) => e.detail.clone(),
        ("social", "accepted" | "declined", Some(b)) => exchange(e, a, b),
        ("romance", "mutual interest", Some(b)) => format!(
            "{a} asked {b} to be more than friends at {}, and {b} said yes.",
            d.rooms[e.room].name
        ),
        ("romance", "first evening", _) | ("social", "shared supper", _) => e.detail.clone(),
        ("social", "quarrel", Some(b)) => {
            let Payload::Quarrel { over, blame, .. } = e.payload else {
                return format!("{a} and {b} fell out.");
            };
            let why = match over {
                sim_core::Over::Unpaid => "a favor left unpaid",
                sim_core::Over::Words => "sharp words",
            };
            let sides = if blame[0] == blame[1] {
                format!("Both blame {}.", d.people[blame[0]].name)
            } else if blame[0] == e.actor {
                "Each blames themself.".into()
            } else {
                "Each blames the other.".into()
            };
            format!("{a} and {b} fell out over {why}. {sides}")
        }
        ("social", "amends", Some(b)) => {
            let Payload::Amends { days, mediator, .. } = e.payload else {
                return e.detail.clone();
            };
            let wait = match days {
                0 => "the same day".into(),
                1 => "after a day".into(),
                n => format!("after {n} days"),
            };
            let help = mediator
                .and_then(|id| d.people.get(id))
                .map(|p| format!(" {} urged them to make up.", p.name))
                .unwrap_or_default();
            format!("{a} and {b} made peace {wait}.{help}")
        }
        ("social", "friends", Some(b)) => format!("{a} and {b} became friends."),
        ("social", "gift", _) => e.detail.clone(),
        ("social", _, Some(b)) if matches!(e.payload, Payload::Urged { .. }) => {
            let Payload::Urged { with, .. } = e.payload else {
                unreachable!()
            };
            format!("{a} urged {b} to make peace with {}.", d.people[with].name)
        }
        ("social", "feud", Some(b)) => format!("{a} won’t sit with {b}."),
        ("social", "care", Some(_)) => match e.payload {
            Payload::Care { item, ill } => format!(
                "While {} was ill, {a} left {} for them.",
                d.people[ill].name, d.items[item].name
            ),
            _ => e.detail.clone(),
        },
        ("social", "stranded", Some(b)) => format!("High winds turned {a} and {b} back."),
        ("health", "ill", _) => format!("{a} came down with a cold."),
        ("vessel", "fault", _) => format!("{a} had boat trouble."),
        ("social", "harbor account", _) | ("vessel", "mend", _) if !e.parents.is_empty() => {
            format!("{}.", e.detail)
        }
        ("work", "dark", _) => format!("{a} lacked a part for the shift."),
        ("postcard", "deliver", Some(b)) => format!("{a} delivered a postcard to {b}."),
        (
            "sledge-refit" | "tool-checkout" | "housing" | "home" | "cart-assembly" | "cart-method",
            _,
            _,
        ) => e.detail.clone(),
        ("supply", "carry", _) => match e.payload {
            Payload::Supply { part, to, .. } => {
                format!(
                    "{a} picked up {} for {}.",
                    d.items[part].name.to_lowercase(),
                    d.rooms[to].name
                )
            }
            _ => format!("{a} {}.", e.detail),
        },
        ("parcel", "round", _) | ("freight", _, _) | ("supply", "drive", _) => {
            format!("{a} {}.", e.detail)
        }
        ("production", "preserved catch" | "cured kelp" | "curing delayed" | "smoked fish", _) => {
            e.detail.clone()
        }
        ("construction", _, _) => format!("{}.", e.detail),
        ("roads", "repair", _) => format!("{a} repaired a stretch of road."),
        _ => match e.payload {
            Payload::Activity {
                act: Act::Travel, ..
            } if e.kind == "complete" => format!("{a} arrived at {}.", d.rooms[e.room].name),
            Payload::Supply { part, .. }
                if e.kind == "deliver" && d.items[part].key == "coarse-salt" =>
            {
                format!("{a} {}.", e.detail)
            }
            Payload::Supply { part, to, .. } if e.kind == "deliver" => {
                format!(
                    "{a} delivered the {} to {} at {}.",
                    d.items[part].name,
                    d.rooms[to].name,
                    d.settlements[d.district(to)].name
                )
            }
            Payload::Surge { .. } | Payload::SecondTrade { .. } | Payload::LostFound { .. } => {
                e.detail.clone()
            }
            Payload::Duty { .. } => format!("{}.", e.detail),
            Payload::BenchLesson { .. } | Payload::Learned { .. } => e.detail.clone(),
            Payload::Craft { item, .. } => format!("{a} made {}.", d.items[item].name),
            Payload::Deliver { resource, kg, .. } => {
                format!("{a} delivered {kg} kg of {}.", d.resources[resource].name)
            }
            Payload::Haul { resource, kg, .. } => {
                format!("{a} hauled {kg} kg of {}.", d.resources[resource].name)
            }
            Payload::Fetch { resource, kg, .. } if kg > 0 => {
                format!("{a} picked up {kg} kg of {}.", d.resources[resource].name)
            }
            Payload::Fetch { resource, .. } => {
                format!("{a} left the {} behind.", d.resources[resource].name)
            }
            Payload::Harvest {
                resource: Some(resource),
                kg,
                ..
            } => format!("{a} gathered {kg} kg of {}.", d.resources[resource].name),
            _ => match peer {
                Some(b) => format!("The log mentions {a} and {b}."),
                None => format!("The log mentions {a}."),
            },
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::Outcome;

    #[test]
    fn turning_points_follow_exact_parents_and_fold_the_same_conversation() {
        let mut rift = social("disagree", true);
        rift.kind = "quarrel".into();
        rift.payload = Payload::Quarrel {
            over: sim_core::Over::Unpaid,
            blame: [1, 0],
            trust: 5,
        };
        let mut peace = social("make amends", true);
        peace.id = 2;
        peace.time += 1440;
        peace.kind = "amends".into();
        peace.parents = vec![1];
        peace.payload = Payload::Amends {
            quarrel: 1,
            days: 1,
            mediator: Some(2),
        };
        let mut friends = peace.clone();
        friends.id = 3;
        friends.kind = "friends".into();
        friends.parents = vec![2];
        friends.payload = Payload::Friends { trust: [12, 13] };
        let events = [friends, peace, rift];
        assert_eq!(
            stories(&events)
                .iter()
                .map(|(_, e)| e.id)
                .collect::<Vec<_>>(),
            vec![3, 1]
        );
        assert_eq!(lead_in(&events, &events[0]).unwrap().id, 2);
        assert!(lead_in(&events[2..], &events[0]).is_none());
        let sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        let d = &sim.state().data;
        assert!(sentence(d, &events[2], &[]).contains("Each blames the other"));
        assert!(sentence(d, &events[1], &[]).contains(&d.people[2].name));
    }

    fn social(action: &str, accepted: bool) -> Event {
        Event {
            actor: 0,
            peer: Some(1),
            room: 2,
            time: 820,
            id: 1,
            parents: vec![],
            links: Vec::new(),
            system: "social".into(),
            kind: if accepted { "accepted" } else { "declined" }.into(),
            outcome: if accepted {
                Outcome::Fine
            } else {
                Outcome::Refused
            },
            detail: if accepted {
                format!("{action} about index maps|internal")
            } else {
                action.into()
            },
            payload: if accepted {
                Payload::Exchange {
                    intent: action.into(),
                    trust_delta: [0, 0],
                    aid: None,
                }
            } else {
                Payload::Failure
            },
        }
    }

    #[test]
    fn news_reports_the_reply_without_promising_results() {
        for (action, yes, no) in [
            (
                "request help",
                "May agreed to help Ana index maps.",
                "May declined Ana’s request for help.",
            ),
            (
                "offer help",
                "May accepted Ana’s offer to help index maps.",
                "May declined Ana’s offer to help.",
            ),
            (
                "disagree",
                "Ana and May disagreed over how to index maps.",
                "May declined to debate with Ana.",
            ),
            (
                "chat",
                "Ana and May chatted about how to index maps.",
                "May declined to talk with Ana.",
            ),
            ("unfamiliar", "May said yes to Ana.", "May said no to Ana."),
        ] {
            assert_eq!(exchange(&social(action, true), "Ana", "May"), yes);
            assert_eq!(exchange(&social(action, false), "Ana", "May"), no);
        }
        for (topic, expected) in [
            ("try rye", "May accepted Ana’s offer to help."),
            ("check grounding", "May accepted Ana’s offer to help."),
            ("   ", "May accepted Ana’s offer to help."),
            ("inspect May’s Relay", "May accepted Ana’s offer to help."),
        ] {
            let mut offer = social("offer help", true);
            offer.detail = format!("offer help about {topic}|internal");
            offer.payload = Payload::Exchange {
                intent: "offer help".into(),
                trust_delta: [0, 0],
                aid: Some(sim_core::Aid {
                    helper: 0,
                    recipient: 1,
                    repayment: false,
                    origin: None,
                    strain_before: 0,
                    relief: 0,
                }),
            };
            assert_eq!(exchange(&offer, "Ana", "May"), expected);
        }
        let mut request = social("request help", true);
        request.detail = "request help about repairing a saw".into();
        assert_eq!(
            exchange(&request, "Ana", "May"),
            "May agreed to help Ana repair a saw."
        );
    }

    #[test]
    fn news_says_what_was_left_for_a_sick_neighbor() {
        let sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        let d = &sim.state().data;
        let item = 0;
        let event = Event {
            kind: "care".into(),
            payload: Payload::Care { item, ill: 1 },
            ..social("offer help", true)
        };
        assert_eq!(
            sentence(d, &event, &[]),
            format!(
                "While {} was ill, {} left {} for them.",
                d.people[1].name, d.people[0].name, d.items[item].name
            )
        );
    }

    #[test]
    fn news_unknown_event_preserves_names_without_guessing() {
        let sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        let d = &sim.state().data;
        let mut e = social("unfamiliar", false);
        e.kind = "unknown".into();
        assert_eq!(
            sentence(d, &e, &[]),
            format!(
                "The log mentions {} and {}.",
                d.people[0].name, d.people[1].name
            )
        );
    }

    #[test]
    fn news_shows_the_handoff_and_remembers_the_delivery() {
        let mut sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        let advance_to = |sim: &mut sim_core::Sim, kind, deadline| {
            let mut seen = sim.state().stats.events;
            loop {
                let now = sim.state().clock.now;
                assert!(now < deadline, "no sledge {kind}");
                sim.advance((now + 5).min(deadline));
                if let Some(event) = sim
                    .state()
                    .events
                    .iter()
                    .rev()
                    .take_while(|event| event.id > seen)
                    .find(|event| event.system == "sledge-refit" && event.kind == kind)
                {
                    return event.clone();
                }
                seen = sim.state().stats.events;
            }
        };
        let event = advance_to(&mut sim, "handoff", 5 * 1440);
        let frame = crate::bridge::Frame::read(&sim, 0);
        let (_, handoff) = filter_stories(&frame.events, Some(Section::Highlights), |_| false)
            .find(|(_, story)| story.id == event.id)
            .expect("the new handoff appears in Highlights");
        let headline = sentence(&sim.state().data, handoff, &[]);
        assert!(headline.contains(&sim.state().data.people[handoff.actor].name));
        assert!(headline.contains("inspection station"));

        // The recent log rolls over, while the object history still has the delivery.
        let delivered = advance_to(&mut sim, "deliver", 8 * 1440);
        sim.advance(delivered.time + 1440);
        let frame = crate::bridge::Frame::read(&sim, 0);
        let delivery = frame.workshop_news.unwrap();
        assert_eq!(delivery.event, delivered.id);
        assert!(!frame.events.iter().any(|e| e.id == delivery.event));
        assert_eq!(delivery.what, "sledge-refit/deliver");
        assert!(
            delivery
                .detail
                .contains(&sim.state().data.people[delivery.actor].name)
                && delivery.detail.contains("Workshop tool cabinet")
        );
    }

    fn visit_event(
        id: u64,
        actor: usize,
        peer: usize,
        venue: usize,
        moment: sim_core::VisitMoment,
        parents: Vec<u64>,
    ) -> Event {
        use sim_core::VisitMoment::*;
        Event {
            id,
            time: 0,
            actor,
            peer: Some(peer),
            room: venue,
            system: "visit".into(),
            kind: match moment {
                Arrived => "arrived",
                Welcomed { .. } => "welcomed",
                Invited { .. } => "invited",
                Reserved => "reserved",
                _ => unreachable!("visit News fixture"),
            }
            .into(),
            detail: String::new(),
            payload: Payload::Visit { venue, moment },
            outcome: Outcome::Fine,
            parents,
            links: vec![],
        }
    }

    fn cafe_welcome(d: &Content, id: u64, parents: Vec<u64>) -> Event {
        let resident = |name| d.people.iter().position(|p| p.name == name).unwrap();
        let cafe = d.rooms.iter().position(|r| r.key == "reach-cafe").unwrap();
        let mut event = visit_event(
            id,
            resident("Ana Li"),
            resident("Pia Vale"),
            cafe,
            sim_core::VisitMoment::Welcomed {
                trust_delta: [2, 2],
            },
            parents,
        );
        event.detail = "Ana Li welcomed Pia Vale at the Cafe in Kettle Reach.".into();
        event
    }

    #[test]
    fn news_shows_the_named_cafe_welcome_and_both_arrivals() {
        use sim_core::VisitMoment::{Arrived, Reserved};
        let (mut state, residents) = sim_core::Sim::initial_state(42, sim_core::ISLAND);
        let welcome = cafe_welcome(&state.data, 402, vec![1, 401]);
        let (ana, pia, cafe) = (welcome.actor, welcome.peer.unwrap(), welcome.room);
        state
            .events
            .push_back(visit_event(1, ana, pia, cafe, Arrived, vec![]));
        // Bury the first arrival beyond the 384-row frame tail and the
        // 12 extra visit rows. The welcome must recover its exact parent.
        for id in 2..401 {
            state
                .events
                .push_back(visit_event(id, ana, pia, cafe, Reserved, vec![]));
        }
        state
            .events
            .push_back(visit_event(401, pia, ana, cafe, Arrived, vec![]));
        state.stats.events = welcome.id;
        state.events.push_back(welcome);
        let sim = sim_core::Sim::restore(state, residents).unwrap();
        let frame = crate::bridge::Frame::read(&sim, 0);
        let welcome = filter_stories(&frame.events, Some(Section::Highlights), |_| false)
            .map(|(_, event)| event)
            .find(|event| {
                event.system == "visit"
                    && event.kind == "welcomed"
                    && sentence(&sim.state().data, event, &[])
                        .contains("Ana Li welcomed Pia Vale at the Cafe in Kettle Reach")
            })
            .expect("the real welcome appears in Highlights");
        assert_eq!(welcome.parents.len(), 2);
        let arrivals = filter_stories(&frame.events, Some(Section::Arrivals), |_| false)
            .filter(|(_, event)| {
                event.system == "visit"
                    && event.kind == "arrived"
                    && welcome.parents.contains(&event.id)
            })
            .count();
        assert_eq!(arrivals, 2);
    }

    #[test]
    fn news_links_the_return_invitation_to_the_first_visit_and_the_return_trip() {
        use sim_core::VisitMoment::{Invited, Welcomed};
        let (mut state, mut residents) = sim_core::Sim::initial_state(42, sim_core::ISLAND);
        let first = cafe_welcome(&state.data, 1, vec![]);
        let (ana, pia) = (first.actor, first.peer.unwrap());
        let bay = state
            .data
            .rooms
            .iter()
            .position(|r| r.key == "bay-pavilion")
            .unwrap();
        let mut invite = visit_event(
            2,
            pia,
            ana,
            bay,
            Invited {
                welcome: 1,
                until: 2880,
            },
            vec![1],
        );
        invite.time = 720;
        invite.detail = "Pia Vale invited Ana Li to the Pavilion in Lantern Bay.".into();
        let mut back = visit_event(
            403,
            pia,
            ana,
            bay,
            Welcomed {
                trust_delta: [2, 2],
            },
            vec![2],
        );
        back.time = 1440;
        back.detail = "Pia Vale welcomed Ana Li at the Pavilion in Lantern Bay, returning the welcome at the Cafe.".into();

        state.events.extend([first, invite]);
        // The first welcome and invitation are hours old and outside the
        // frame tail. Reading the return story must reach both by event ID.
        for id in 3..403 {
            let mut chatter = social("chat", true);
            chatter.id = id;
            chatter.time = 1200;
            state.events.push_back(chatter);
        }
        state.clock.now = back.time;
        state.stats.events = back.id;
        state.events.push_back(back);
        for p in state.data.active_residents() {
            residents[p.id].start = state.clock.now;
            residents[p.id].end = state.clock.now + 1;
        }
        let sim = sim_core::Sim::restore(state, residents).unwrap();
        let frame = crate::bridge::Frame::read(&sim, 0);
        let d = &sim.state().data;
        let highlights: Vec<_> =
            filter_stories(&frame.events, Some(Section::Highlights), |_| false)
                .map(|(_, e)| e)
                .collect();
        let back = highlights
            .iter()
            .find(|e| e.kind == "welcomed" && e.detail.contains("returning the welcome"))
            .expect("the return welcome is a top story");
        let (invite, none) = visit_links(&frame.events, back);
        let invite = invite.expect("the return welcome links its invitation");
        assert!(none.is_none());
        assert_eq!(invite.kind, "invited");
        assert!(highlights.iter().any(|e| e.id == invite.id));
        assert!(sentence(d, invite, &[]).contains(" invited "));
        // The invitation points back to the first welcome and on to the
        // real return visit, whose room the camera link opens.
        let (first, answer) = visit_links(&frame.events, invite);
        let first = first.expect("the first welcome stays in view");
        assert_eq!(first.kind, "welcomed");
        assert_eq!(
            (first.actor, first.peer),
            (invite.peer.unwrap(), Some(invite.actor))
        );
        assert_eq!(answer.map(|e| e.id), Some(back.id));
        assert_ne!(d.district(place(back)), d.district(place(first)));
    }

    #[test]
    fn news_tells_a_courtship_once_it_starts_and_skips_routine_evenings() {
        let sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        let d = &sim.state().data;
        let romance = |id: u64, system: &str, kind: &str| {
            let mut e = social("chat", true);
            e.id = id;
            e.system = system.into();
            e.kind = kind.into();
            e.payload = Payload::Romance;
            e.detail = format!("{kind} detail");
            e
        };
        let events = vec![
            romance(5, "romance", "evening together"),
            romance(4, "romance", "declined"),
            romance(3, "family", "made plans"),
            romance(2, "romance", "first evening"),
            romance(1, "romance", "mutual interest"),
        ];
        let kinds: Vec<_> = stories(&events)
            .into_iter()
            .map(|(section, e)| (section, e.kind.as_str()))
            .collect();
        assert_eq!(
            kinds,
            [
                (Section::Highlights, "made plans"),
                (Section::Highlights, "first evening"),
                (Section::Highlights, "mutual interest"),
            ]
        );
        let (a, b, room) = (&d.people[0].name, &d.people[1].name, &d.rooms[2].name);
        assert_eq!(
            sentence(d, &events[4], &[]),
            format!("{a} asked {b} to be more than friends at {room}, and {b} said yes.")
        );
        assert_eq!(sentence(d, &events[3], &[]), "first evening detail");
    }

    #[test]
    fn news_keeps_routine_flight_progress_out_of_top_stories() {
        let flight = |id: u64, kind: &str| {
            let mut e = social("chat", true);
            e.id = id;
            e.system = "air service".into();
            e.kind = kind.into();
            e.payload = Payload::AirService { room: 2 };
            e
        };
        let events = [
            flight(8, "incident"),
            flight(7, "delayed"),
            flight(6, "arrived"),
            flight(5, "boarded"),
            flight(4, "set off"),
            flight(3, "booked"),
            flight(2, "stranded"),
        ];
        let rows: Vec<_> = stories(&events)
            .into_iter()
            .map(|(section, event)| (section, event.kind.as_str()))
            .collect();
        assert_eq!(
            rows,
            [
                (Section::Highlights, "incident"),
                (Section::Highlights, "delayed"),
                (Section::Highlights, "stranded"),
                (Section::Arrivals, "arrived"),
                (Section::Local, "boarded"),
                (Section::Local, "set off"),
                (Section::Local, "booked"),
            ]
        );
    }

    #[test]
    fn news_keeps_original_events_ahead_of_repeated_chatter() {
        let mut events = vec![social("chat", true); 45];
        events[1].actor = 1;
        events[1].peer = Some(0);
        let mut arrival = social("chat", true);
        arrival.system = "activity".into();
        arrival.kind = "complete".into();
        arrival.peer = None;
        arrival.payload = Payload::Activity {
            act: Act::Travel,
            object: None,
            hobby: None,
            precip: false,
        };
        events.push(arrival);
        events.push(social("request help", false));
        events.push(social("offer help", true));
        let mut parcel = social("chat", true);
        parcel.system = "parcel".into();
        parcel.kind = "round".into();
        events.push(parcel);
        let mut trouble = social("chat", false);
        trouble.kind = "quarrel".into();
        events.push(trouble);
        let event_count = events.len() as u64;
        for (index, event) in events.iter_mut().enumerate() {
            event.id = event_count - index as u64;
        }
        assert_eq!(filter_stories(&events, None, |_| false).count(), 2);
        let local: Vec<_> = filter_stories(&events, Some(Section::Local), |_| false).collect();
        assert_eq!(local.len(), 1);
        assert!(std::ptr::eq(local[0].1, &events[0]));
        assert_eq!(
            filter_stories(&events, Some(Section::Arrivals), |_| false).count(),
            0
        );
        let rows = stories(&events);
        assert_eq!(rows.len(), 2);
        for ((_, row), index) in rows.iter().zip([49, 0]) {
            assert!(std::ptr::eq(*row, &events[index]));
        }
    }

    /// One seeded fishing trip read from the kernel, the Preview pose and
    /// News: the same crew, boat, water and catch event on every side, and
    /// nothing afloat once the crew is ashore. A cancelled haul and a
    /// harvest on land are the controls: neither is told as a catch.
    #[test]
    fn seed_42_fishing_trip_matches_across_sim_preview_and_news() {
        use sim_core::VoyageStage as Stage;
        let mut sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        let mut crew = None;
        let mut stages = vec![];
        let mut catch = None;
        let mut land_harvest = None;
        for minute in 0..(10 * 1440) {
            sim.advance(minute);
            let d = &sim.state().data;
            if crew.is_none() {
                crew = (0..d.people.len()).find(|&i| {
                    sim.voyage(i).is_some_and(|v| v.stage == Stage::Outbound)
                        && sim.get(i).plan.as_ref().is_some_and(|p| p.act == Act::Work)
                });
            }
            if land_harvest.is_none() {
                land_harvest = sim
                    .state()
                    .events
                    .iter()
                    .rev()
                    .take(16)
                    .find(|e| {
                        e.kind == "harvest"
                            && matches!(
                                e.payload,
                                Payload::Harvest {
                                    resource: Some(_),
                                    ..
                                }
                            )
                            && Catch::of(d, e).is_none()
                    })
                    .cloned();
            }
            let Some(i) = crew else { continue };
            let voyage = sim.voyage(i);
            let fresh = catch.is_none().then(|| {
                sim.state()
                    .events
                    .iter()
                    .rev()
                    .take(32)
                    .find_map(|e| Catch::of(d, e).filter(|c| c.crew == i))
            });
            let changed = stages.last() != Some(&voyage.map(|v| v.stage));
            if !changed && fresh.flatten().is_none() {
                continue;
            }
            stages.push(voyage.map(|v| v.stage));
            let frame = crate::bridge::Frame::read(&sim, i);
            let pose = &frame.poses[i];
            // Preview's pose carries the kernel's own read, unchanged.
            assert_eq!(pose.voyage, voyage);
            let now = doing(d, &frame, i);
            match voyage {
                Some(v) => {
                    assert_eq!((v.crew, Some(v.boat)), (i, sim.get(i).boat));
                    let boat = sim.thing(v.boat).unwrap();
                    assert_eq!(boat.user, Some(i));
                    let caption = frame.voyage_caption(d, &v);
                    assert!(caption.contains(&boat.name), "{caption}");
                    assert_eq!(now.to_lowercase(), format!("is {}", caption.to_lowercase()));
                    eprintln!("m{minute} {} · {caption}", d.people[i].name);
                }
                None => {
                    assert!(!now.contains("aboard"), "{now}");
                    eprintln!("m{minute} {} {now}", d.people[i].name);
                }
            }
            if let Some(Some(c)) = fresh {
                catch = Some(c);
                let event = frame
                    .events
                    .iter()
                    .find(|e| e.id == c.event)
                    .expect("the catch reaches the preview frame");
                let headline = sentence(d, event, &frame.vessels);
                assert_eq!(c.boat, voyage.map(|v| v.boat));
                assert!(stories(&frame.events).iter().any(|(_, e)| e.id == c.event));
                let angles = angles(d, &frame, event);
                assert_eq!((angles.then, angles.now), (Some(c.water), Some(i)));
                eprintln!("m{minute} News: {headline} (event #{})", c.event);
            }
            if catch.is_some() && voyage.is_none() && stages.contains(&Some(Stage::Returning)) {
                break;
            }
        }
        let d = &sim.state().data;
        let catch = catch.expect("the crew's catch is recorded at sea");
        assert_eq!(stages[0], Some(Stage::Outbound));
        assert!(stages.contains(&Some(Stage::Working)));
        assert!(stages.contains(&Some(Stage::Returning)));
        assert_eq!(stages.last(), Some(&None), "the trip ends ashore");
        assert_eq!(sim.get(catch.crew).boat, None);
        let frame = crate::bridge::Frame::read(&sim, catch.crew);
        let boat = sim
            .thing(catch.boat.expect("the catch records its boat"))
            .unwrap();
        let event = sim
            .state()
            .events
            .iter()
            .find(|e| e.id == catch.event)
            .unwrap();
        let headline = format!(
            "{} caught {} kg of {} aboard {}.",
            d.people[catch.crew].name, catch.kg, d.resources[catch.resource].name, boat.name
        );
        assert_eq!(sentence(d, event, &frame.vessels), headline);

        let (_, row) = crate::chronicle::logbook::Reader::default()
            .entry(&sim, event)
            .expect("the catch can be read without the voyage's earlier events");
        assert_eq!(row.boat, catch.boat);
        assert!(row.text.contains(&boat.name));

        // Recreate the previous save schema by omitting the new field.
        let bytes = serde_json::to_vec(&sim.save_view()).unwrap();
        let mut legacy: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        for event in legacy[0]["events"].as_array_mut().unwrap() {
            if let Some(harvest) = event["payload"]
                .get_mut("Harvest")
                .and_then(serde_json::Value::as_object_mut)
            {
                harvest.remove("boat");
            }
        }
        let (state, agents) = serde_json::from_value(legacy).unwrap();
        let restored = sim_core::Sim::restore(state, agents).unwrap();
        let old = restored
            .state()
            .events
            .iter()
            .find(|e| e.id == catch.event)
            .unwrap();
        assert_eq!(Catch::of(d, old).unwrap().boat, None);
        assert_eq!(
            sentence(d, old, &frame.vessels),
            format!(
                "{} caught {} kg of {} at {}.",
                d.people[catch.crew].name,
                catch.kg,
                d.resources[catch.resource].name,
                d.rooms[catch.water].name
            )
        );

        let mut cancelled = sim
            .state()
            .events
            .iter()
            .find(|e| e.id == catch.event)
            .unwrap()
            .clone();
        cancelled.kind = "rough_seas".into();
        cancelled.payload = Payload::Failure;
        let told = sentence(d, &cancelled, &[]);
        assert!(told.starts_with("Rough seas stopped") && !told.contains("caught"));
        let land = land_harvest.expect("a harvest on land in ten days");
        assert!(sentence(d, &land, &[]).contains(" gathered "));
    }
}
