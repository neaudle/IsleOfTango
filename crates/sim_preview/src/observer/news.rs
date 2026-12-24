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
    if let Some(g) = &pose.angling {
        use sim_core::angling::Phase;
        return match g.phase {
            Phase::Cast => "is casting out from the shore",
            Phase::Wait => "is fishing from the shore, watching the float",
            Phase::Bite => "has a bite",
            Phase::Reel => "is reeling in a fish",
            Phase::Landed => "has just landed a fish",
            Phase::Lost => "has just lost a fish",
            Phase::Rig => "is tying on a new hook",
            Phase::Pack => "is winding in after fishing",
        }
        .into();
    }
    if let Some((pursuit, _)) = frame.pursuits.iter().find(|(_, people)| people.contains(&who)) {
        use sim_core::pursuits::Pursuit;
        let activity = match pursuit {
            Pursuit::BoardGame => Some("is playing tic-tac-toe"),
            Pursuit::Cups => Some("is playing dice cups"),
            Pursuit::Range => Some("is practising at the target range"),
            Pursuit::Cooking => Some("is cooking"),
            Pursuit::FieldGame => Some("is playing a field game"),
            _ => None,
        };
        if let Some(activity) = activity {
            return format!("{activity} at {}", d.rooms[pose.room].name);
        }
    }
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
    let mut boat_incidents = HashSet::new();
    let mut cookouts = HashSet::new();
    let mut storm_stages = HashSet::new();
    let mut groups = HashSet::new();
    let mut repaid = HashSet::new();
    let mut errands = 0;
    for e in events {
        if hidden(e) || folded.contains(&e.id) {
            continue;
        }
        // One row tells a whole group: everyone kept ashore by the same sea,
        // everyone who woke with the same cold, each step of one delivery.
        if let Some(key) = group_key(e)
            && !groups.insert(key)
        {
            continue;
        }
        // A favor repaid is the story; setting out to repay it leads only
        // until then.
        if let Payload::Exchange { aid: Some(aid), .. } = &e.payload
            && aid.repayment
            && e.kind == "accepted"
        {
            repaid.insert((aid.helper, aid.recipient));
        }
        if let Payload::Decision(plan) = &e.payload
            && let Some(peer) = plan.peer
            && repaid.contains(&(e.actor, peer))
        {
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
            // Most days hold twenty of these walks. The two newest lead;
            // the rest wait for the favor itself.
            ("utility", "choose") if favor_origin(events, e).is_some() => {
                errands += 1;
                if errands > 2 {
                    continue;
                }
                Highlights
            }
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
            // What the observer set going is the observer's own news.
            ("spirit", "whisper" | "meal") => Highlights,
            ("spirit", _) => Local,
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
                // A greeting, a chat about nothing and a talk that never
                // started are not worth a line.
                "greet" | "complain" => continue,
                // Shop talk between two people at work, a question about
                // the job and a bare thank-you are the hum of the day. What
                // they lead to (a quarrel, a favor, a friendship) is told.
                "chat" | "question" | "appreciate" | "disagree" => continue,
                _ if e.kind == "declined" => continue,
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
            ("freight", "stacking" | "shop shortage") => Local,
            // The truck being loaded and driven home empty are steps of a
            // delivery News already tells.
            ("freight", "loading" | "returning") => continue,
            // Routine landings, a full curing shelf and a patched road
            // are the day's work.
            ("resources", "landed catch") | ("production", "curing delayed")
            | ("roads", "repair") => continue,
            // Told once by the crews who could not launch.
            ("social", "stranded") => continue,
            // A win is news. A drawn board and the quiet hour after are not.
            (sim_core::table_game::OFFER, "draw") => Local,
            (sim_core::table_game::OFFER, "changed plans") => continue,
            (
                "housing" | "freight" | "cart-assembly" | "cart-method" | "hunting" | "power"
                | "wastewater" | "flood" | "ford",
                _,
            )
            | ("nature", "observed" | "missed sighting") => Highlights,
            (sim_core::target_range::OFFER, "finished" | "cleared the board") => Highlights,
            (sim_core::target_range::OFFER, "missed the board") => Local,
            (sim_core::cups::OFFER, "won") => Highlights,
            // A bid with nothing behind it, seen through, is worth a line.
            (sim_core::cups::OFFER, "caught bluffing" | "level") => Local,
            // The other calls of a game, chairs pulled up and cups put away
            // are for whoever is watching the table.
            (sim_core::cups::OFFER, _) => continue,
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
            // The daily wind notice, a soak, a wash and who had which tool
            // are routine.
            ("weather", "ferry outlook") | ("wash house", _) | ("work", "tool duty")
            | ("home", "wash started" | "wash finished") => continue,
            ("home", "room taken" | "wash deferred") => Local,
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
            ("social", "shared supper") => continue,
            // A word to the cook is a small turn between two people. A pot
            // made from a named catch leads; one from the stores is local.
            ("kitchen", "thanked the cook") if e.detail.contains("own catch") => Highlights,
            ("kitchen", "thanked the cook") => continue,
            ("kitchen", "pot on") if !e.detail.ends_with("from the stores.") => Highlights,
            // A bowl carried across to someone who went without is a choice
            // somebody made; taking it from the table is the step before.
            ("kitchen", "carried a bowl") => Highlights,
            // So is a bowl given up to someone else at the table, or split
            // with them. An offer that was refused is local colour.
            ("kitchen", "gave up a bowl" | "split a bowl") => Highlights,
            ("kitchen", "offered a bowl") => Local,
            // A pot that caught cost the table servings, and one that went
            // exactly right is rare: both lead. Too much salt, and what a
            // diner said about any of them, are local colour.
            ("kitchen", "pot caught" | "pot fine") => Highlights,
            ("kitchen", "pot salty" | "praised the pot" | "remarked on the pot") => Local,
            // A plan to meet: the asking and an ordinary meeting are local
            // colour. Someone left waiting, the apology after, and a second
            // try kept are what lead.
            ("meetup", "stood up" | "said sorry") => Highlights,
            ("meetup", "met") if e.detail.contains("had promised") => Highlights,
            ("meetup", _) => Local,
            // Rod fishing: a fish worth telling about, landed or lost,
            // leads. The catch reaching the kitchen is local colour, and
            // every cast, small fish and winding in stays in the Log.
            (sim_core::angling::SYSTEM, "landed a big one" | "lost a big one") => Highlights,
            (sim_core::angling::SYSTEM, "brought in") => Local,
            (sim_core::angling::SYSTEM, _) => continue,
            // A big pot scraped clean says how many it fed. A pot from the
            // stores going on, or a small one finished, is in the Log.
            ("kitchen", _) => continue,
            ("vessel", "mend")
                if matches!(e.payload, Payload::Mend { .. }) && !e.parents.is_empty() =>
            {
                Highlights
            }
            ("resources", "rough_seas") => Highlights,
            // Each load gathered, carried and set down is in the Log.
            ("resources", "harvest" | "haul" | "fetch" | "deliver") => continue,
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
    if e.kind == "accepted"
        && let Payload::Exchange { aid: Some(aid), .. } = &e.payload
        && aid.repayment
    {
        let (helper, helped) = if aid.helper == e.actor { (a, b) } else { (b, a) };
        return format!("{helper} returned a favor and lent {helped} a hand.");
    }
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

/// Headlines that stay in the feed for the rest of the day, after the busy
/// tail of ordinary events has moved on. Only what needs no other event to
/// be understood, and only kinds that stay rare.
/// What was said, line by line, under a conversation or what came of it.
pub(crate) fn show_words(ui: &mut bevy_egui::egui::Ui, d: &Content, said: &[sim_core::Line]) {
    for line in said {
        let name = d.people.get(line.who).map_or("Someone", |p| p.name.as_str());
        ui.label(
            bevy_egui::egui::RichText::new(format!(
                "{}: “{}”",
                name.split(' ').next().unwrap_or(name),
                line.text
            ))
            .italics()
            .color(bevy_egui::egui::Color32::from_rgb(226, 220, 204)),
        );
    }
}

pub(crate) fn lasting(e: &Event) -> bool {
    if turning_point(e) {
        return true;
    }
    match (e.system.as_str(), e.kind.as_str()) {
        ("health", "ill")
        | ("resources", "could not launch" | "rough_seas")
        | ("social", "quarrel" | "amends" | "care" | "feud")
        | ("romance", "mutual interest" | "first evening")
        | ("family", "birth" | "made plans")
        | ("birthday", "held" | "missed" | "called off")
        | ("visit", "welcomed")
        | ("power", "outage" | "restored")
        | ("vessel", "fault")
        | ("trend", "started")
        | ("thanks", "raised a cup")
        | ("spirit", "meal")
        | ("kitchen", "thanked the cook" | "carried a bowl" | "gave up a bowl" | "split a bowl")
        | ("kitchen", "pot caught" | "pot fine" | "praised the pot")
        | ("meetup", "stood up" | "said sorry")
        | (sim_core::angling::SYSTEM, "landed a big one" | "lost a big one")
        | ("welcome", "checked in")
        | ("nature", "observed")
        | ("clinic", "seen" | "rider call")
        | ("boat-assist", _)
        | ("flood" | "ford" | "inquiry" | "hunting", _)
        | (sim_core::target_range::OFFER, "finished" | "cleared the board")
        | (sim_core::field_game::OFFER, "won" | "draw")
        | (sim_core::cups::OFFER, "won")
        | (sim_core::table_game::OFFER, "won") => true,
        ("weather", "forecast" | "damage" | "aftermath") => true,
        _ => false,
    }
}

/// Events News tells as one row: the same thing happening to many people on
/// the same day, or the steps of one errand. The newest stands for them all.
fn group_key(e: &Event) -> Option<(u8, u64, usize)> {
    let day = e.time / 1440;
    Some(match (e.system.as_str(), e.kind.as_str()) {
        ("health", "ill") => (0, day, 0),
        ("resources", "could not launch") => (1, day, e.room),
        ("resources", "rough_seas") => (2, day, 0),
        ("resources", "landed catch") => (3, day, e.room),
        ("production", "curing delayed") => (4, day, 0),
        ("freight", "unloading") | ("supply", "drive") => (5, day, e.actor),
        ("supply", "deliver") if matches!(e.payload, Payload::Freight { .. }) => {
            (5, day, e.actor)
        }
        ("visit", "departed" | "ferry") => (6, day, e.actor),
        ("freight", "shop shortage") => (7, day, e.room),
        ("roads", "repair") => (8, day, 0),
        // One row per kitchen: the newest pot, and the newest one finished.
        ("kitchen", "pot on") => (9, day, e.room),
        ("kitchen", "pot empty") => (10, day, e.room),
        _ => return None,
    })
}

/// Everyone in the feed who shares `e`'s group, newest first, each once.
fn group<'a>(events: &'a [Event], e: &Event) -> Vec<&'a Event> {
    let Some(key) = group_key(e) else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    events
        .iter()
        .filter(|other| group_key(other) == Some(key) && seen.insert(other.actor))
        .collect()
}

fn count(n: usize) -> String {
    const WORDS: [&str; 13] = [
        "no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
        "eleven", "twelve",
    ];
    WORDS.get(n).map_or_else(|| n.to_string(), |w| w.to_string())
}

/// "Ana Li", "Ana Li and Bo Vale", "Ana Li, Bo Vale and three others".
fn names(d: &Content, members: &[&Event]) -> String {
    let name = |e: &Event| d.people.get(e.actor).map_or("someone", |p| p.name.as_str());
    match members {
        [] => "Nobody".into(),
        [a] => name(a).into(),
        [a, b] => format!("{} and {}", name(a), name(b)),
        [a, b, c] => format!("{}, {} and {}", name(a), name(b), name(c)),
        [a, b, rest @ ..] => format!(
            "{}, {} and {} others",
            name(a),
            name(b),
            count(rest.len())
        ),
    }
}

/// The line News shows for `e`. Unlike `sentence` it can read the rest of the
/// feed, so one row speaks for everyone the same thing happened to.
pub(crate) fn headline(
    d: &Content,
    events: &[Event],
    e: &Event,
    vessels: &[sim_core::ThingRecord],
) -> String {
    let members = group(events, e);
    let room = |r: usize| d.rooms.get(r).map_or("the harbor", |r| r.name.as_str());
    match (e.system.as_str(), e.kind.as_str()) {
        ("health", "ill") if members.len() > 1 => {
            format!("{} came down with colds overnight.", names(d, &members))
        }
        ("resources", "could not launch") if members.len() > 1 => format!(
            "Too rough to put out from {}: {} stayed ashore.",
            room(e.room),
            names(d, &members)
        ),
        ("resources", "rough_seas") if members.len() > 1 => {
            let wind = e
                .detail
                .split_once(": ")
                .and_then(|(_, rest)| rest.split_once(" over "))
                .map(|(wind, _)| wind);
            match wind {
                Some(wind) => format!(
                    "{} called off their hauls: {wind}.",
                    names(d, &members)
                ),
                None => format!("{} called off their hauls.", names(d, &members)),
            }
        }
        ("resources", "landed catch") if members.len() > 1 => format!(
            "{} crews have landed catches at {} today. {}",
            capital(&count(members.len())),
            room(e.room),
            sentence(d, e, vessels)
        ),
        ("roads", "repair") if members.len() > 1 => {
            format!("{} have been mending the road today.", names(d, &members))
        }
        ("utility", "choose") if favor_origin(events, e).is_some() => {
            let line = sentence(d, e, vessels);
            match line.strip_suffix('.') {
                Some(body) => format!("{body}, to return a favor."),
                None => line,
            }
        }
        _ => sentence(d, e, vessels),
    }
}

fn capital(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Event details are written for the log. News drops the wear counter, empty
/// tallies and doubled stops, and ends every line as a sentence.
fn tidy(mut line: String) -> String {
    if let Some(start) = line.find(" (")
        && let Some(len) = line[start..].find(" wear left)")
    {
        line.replace_range(start..start + len + " wear left)".len(), "");
    }
    // A duty's roster name and length: "(Checking lines, 110 min)".
    if line.trim_end_matches('.').ends_with(" min)")
        && let Some(start) = line.rfind(" (")
    {
        line.truncate(start);
    }
    let mut line = line
        .replace(" and 0 of trail are torn up", " are torn up")
        .replace(" and unloaded 0 sacks of rye flour", " with no rye flour aboard")
        .replace("..", ".");
    let trimmed = line.trim_end().len();
    line.truncate(trimmed);
    if !line.ends_with(['.', '!', '?', '”', '"']) {
        line.push('.');
    }
    line
}

pub(crate) fn sentence(d: &Content, e: &Event, vessels: &[sim_core::ThingRecord]) -> String {
    tidy(told(d, e, vessels))
}

fn told(d: &Content, e: &Event, vessels: &[sim_core::ThingRecord]) -> String {
    if e.system == "tourist" || matches!(e.payload, Payload::Weather { .. }) {
        return e.detail.clone();
    }
    // A plan to meet is written as a whole sentence where it happens.
    if e.system == "meetup" || e.system == sim_core::angling::SYSTEM {
        return e.detail.clone();
    }
    // A pot's own sentence already names the cook, the dish and the catch.
    if e.system == "kitchen" {
        return match e.detail.split_once(": ") {
            Some((thanks, _)) if e.kind == "thanked the cook" => format!("{thanks}."),
            _ => e.detail.clone(),
        };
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
        return format!("{a} set out for {} to find {}.", room.name, person.name);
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
            | sim_core::cups::OFFER
            | sim_core::field_game::OFFER
            | sim_core::target_range::OFFER,
            _,
            _,
        ) => e.detail.clone(),
        ("spirit", _, _) => e.detail.clone(),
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
        ("social", "friends", Some(b)) => {
            let home = |who: Option<usize>| who.and_then(|w| d.people.get(w)).map(|p| p.home);
            if home(Some(e.actor)).is_some() && home(Some(e.actor)) == home(e.peer) {
                format!("{a} and {b}, who share a home, have grown close.")
            } else {
                format!("{a} and {b} became friends.")
            }
        }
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
        ("vessel", "fault", _) => match e.detail.split_once(": ") {
            Some((boat, fault)) => {
                let fault = fault.split(" (").next().unwrap_or(fault);
                format!("{a} found {fault} on {boat}.")
            }
            None => format!("{}, with {a} aboard.", e.detail),
        },
        ("vessel", "mend", _) if !e.parents.is_empty() => {
            let detail = e.detail.split(" (").next().unwrap_or(&e.detail);
            match detail.split_once(": ") {
                Some((boat, "hull gone over")) => format!("{a} went over the hull of {boat}."),
                Some((boat, work)) => match work.strip_suffix(" put right") {
                    Some(fault) => format!("{a} put right {fault} on {boat}."),
                    None => format!("{boat}: {work}."),
                },
                None => format!("{detail}."),
            }
        }
        ("social", "harbor account", _) if !e.parents.is_empty() => {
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
                    "{a} delivered the {} to {} in {}.",
                    d.items[part].name.to_lowercase(),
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

    #[test]
    fn spoken_lines_keep_pace_with_the_clock() {
        use crate::panel::line_now;
        // At reading speed each line holds for a few seconds, then a rest.
        assert_eq!(line_now(3, 1, 100, 100, 116, 0.), Some(0));
        assert_eq!(line_now(3, 1, 100, 100, 116, 5.), Some(1));
        assert_eq!(line_now(3, 1, 100, 100, 116, 13.), Some(2));
        assert_eq!(line_now(3, 1, 100, 100, 116, 20.), None);
        assert_eq!(line_now(3, 1, 100, 100, 116, 28.), Some(0));
        // Run fast, the lines are spread over the talk itself.
        assert_eq!(line_now(2, 100, 100, 100, 116, 0.), Some(0));
        assert_eq!(line_now(2, 100, 108, 100, 116, 0.), Some(1));
        assert_eq!(line_now(2, 100, 116, 100, 116, 0.), Some(1));
        assert_eq!(line_now(0, 1, 100, 100, 116, 0.), None);
    }

    /// A whisper reaches the player: the selected resident's frame offers
    /// thoughts to whisper, keeps what came of one, and News tells it.
    #[test]
    fn a_whisper_reaches_the_frame_and_the_news() {
        let mut sim = sim_core::Sim::new(42, sim_core::ISLAND);
        sim.advance(1440 + 14 * 60);
        let mut cache = crate::bridge::FrameCache::default();
        let people = sim.state().data.people.len();
        let who = (0..people)
            .find(|&i| {
                let Some(c) = sim.whisper_choices(i).first().cloned() else {
                    return false;
                };
                let offered = crate::bridge::Frame::read_cached(&sim, i, &mut cache);
                assert_eq!(offered.whisper.choices.first(), Some(&c));
                assert!(offered.whisper.block.is_none());
                sim.whisper(i, c.nudge, c.peer) == Ok(true)
            })
            .expect("somebody heeds a whisper");
        let f = crate::bridge::Frame::read_cached(&sim, who, &mut cache);
        assert!(f.whisper.choices.is_empty());
        assert!(f.whisper.block.as_ref().is_some_and(|b| b.contains("already carrying")));
        let told = f.whisper.told.iter().find(|t| t.who == who && t.heeded).unwrap();
        assert!(told.open && told.steps.len() == 1);
        let d = &sim.state().data;
        let row = stories(&f.events)
            .into_iter()
            .find(|(_, e)| e.system == "spirit" && e.actor == who)
            .expect("the whisper is in the News");
        assert_eq!(row.0, Section::Highlights);
        let line = headline(d, &f.events, row.1, &f.vessels);
        assert!(line.contains("thought of"), "{line}");
        assert_eq!(row.1.said.len(), 1);
        sim.advance(1440 + 21 * 60);
        let f = crate::bridge::Frame::read_cached(&sim, who, &mut cache);
        let told = f.whisper.told.iter().find(|t| t.who == who && t.heeded).unwrap();
        assert!(!told.open, "{told:?}");
        assert!(told.steps.len() >= 2, "{told:?}");
    }

    /// A live frame carries the words of the talks going on in it.
    #[test]
    fn a_frame_carries_what_is_being_said() {
        let mut sim = sim_core::Sim::new(42, sim_core::ISLAND);
        let mut cache = crate::bridge::FrameCache::default();
        let (mut heard, mut pairs) = (0, 0);
        for step in 1..=40 {
            sim.advance(8 * 60 + step * 7);
            let frame = crate::bridge::Frame::read_cached(&sim, 0, &mut cache);
            for (i, pose) in frame.poses.iter().enumerate() {
                if matches!(pose.act, sim_core::Act::Talk) && pose.partner.is_some_and(|j| i < j) {
                    let j = pose.partner.unwrap();
                    let spoken = frame.events.iter().any(|e| {
                        e.time == pose.start
                            && !e.said.is_empty()
                            && ((e.actor == i && e.peer == Some(j))
                                || (e.actor == j && e.peer == Some(i)))
                    });
                    // Advice on a room, a visit's welcome and a barter have
                    // no words yet; those pairs keep the plain talk cue.
                    heard += usize::from(spoken);
                    pairs += 1;
                }
            }
        }
        assert!(heard > 10 && heard * 10 >= pairs * 8, "{heard} of {pairs}");
    }

    #[test]
    fn tidy_ends_every_line_as_a_sentence() {
        assert_eq!(
            tidy("Auklet: a cracked oarlock put right (7798 wear left)".into()),
            "Auklet: a cracked oarlock put right."
        );
        assert_eq!(
            tidy("Ada walked the deck with the signal lamp (Checking lines, 110 min).".into()),
            "Ada walked the deck with the signal lamp."
        );
        assert_eq!(tidy("loading for the Market..".into()), "loading for the Market.");
        assert_eq!(tidy("Gold wins!".into()), "Gold wins!");
    }

    /// Twelve days of the whole island: Top stories stay a short read, and
    /// nothing the same sea or the same cold did to many people is told
    /// person by person.
    #[test]
    #[ignore = "about a minute; run after changing what News selects"]
    fn top_stories_stay_selective() {
        let mut sim = sim_core::Sim::new(42, sim_core::ISLAND);
        let mut cache = crate::bridge::FrameCache::default();
        let mut most = 0;
        for step in 1..=(3 * 24 * 4) {
            sim.advance(step * 15);
            let f = crate::bridge::Frame::read_cached(&sim, 0, &mut cache);
            let d = &sim.state().data;
            let top: Vec<_> = stories(&f.events)
                .into_iter()
                .filter(|(section, _)| *section == Section::Highlights)
                .map(|(_, e)| headline(d, &f.events, e, &f.vessels))
                .collect();
            most = most.max(top.len());
            for line in &top {
                assert!(line.ends_with(['.', '!', '?']), "{line}");
                assert!(!line.contains(" wear left"), "{line}");
            }
            let colds = top.iter().filter(|l| l.contains("came down with")).count();
            assert!(colds <= 2, "{top:#?}");
        }
        assert!(most < 40, "{most} top stories at once");
    }

    /// Prints every News row of twelve island days as it first appears:
    /// cargo test --offline -q -p sim_preview survey -- --ignored --nocapture
    #[test]
    #[ignore = "a reading aid, not a check"]
    fn survey() {
        let mut sim = sim_core::Sim::new(42, sim_core::ISLAND);
        let mut seen = HashSet::new();
        let mut cache = crate::bridge::FrameCache::default();
        for step in 1..=(12 * 24 * 4) {
            sim.advance(step * 15);
            let f = crate::bridge::Frame::read_cached(&sim, 0, &mut cache);
            let d = &sim.state().data;
            let span = f.events.iter().take(384).map(|e| e.time).min().unwrap_or(0);
            if step % 8 == 0 {
                println!("SPAN t={} window={}min n={}", step * 15, step * 15 - span, f.events.len());
            }
            for (section, e) in stories(&f.events) {
                if seen.insert(e.id) {
                    println!(
                        "NEWS {:?} d{} {:02}:{:02} [{}/{}] {}",
                        section,
                        e.time / 1440,
                        e.time / 60 % 24,
                        e.time % 60,
                        e.system,
                        e.kind,
                        headline(d, &f.events, e, &f.vessels)
                    );
                }
            }
        }
    }
}
