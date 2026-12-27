//! How events are worded, and which of them are worth the story camera.
//! There is no News panel any more: these sentences caption the camera's
//! shots, the pinned list, the Chronicle and what a resident is doing.
//! Events are read newest first. Keep the original event for navigation,
//! even when the sentence starts with the person who replied.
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
    // A ferry interruption is told at the ferry; what a rider did about it,
    // where the rider was.
    let interruption = match event.payload {
        Payload::FerryService { .. } if event.kind == "out of service" => true,
        Payload::FerryService { .. } => !event.parents.is_empty(),
        _ => false,
    };
    if interruption {
        return match event.payload {
            Payload::FerryService { ferry, .. }
                if !matches!(event.kind.as_str(), "changed plans" | "turned back" | "went around") => ferry,
            _ => event.room,
        };
    }
    match event.payload {
        Payload::Decision(ref plan) => plan.to,
        Payload::GridPower { site, .. } => site,
        Payload::FerryService { ferry, .. } => ferry,
        Payload::Welcome { venue, .. } => venue,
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
        // A birthday supper is told at its table; a gift shown later, at home.
        Payload::BirthdayParty { venue, .. } => venue,
        _ => event.room,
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
    if let Some(action) = crate::school::tag_action(frame, who) {
        return action;
    }
    if let Some(out) = crate::yard::doing(d, pose) {
        return out;
    }
    if let Some(out) = crate::nook::doing(d, frame, who) {
        return out;
    }
    if let Some(out) = crate::tug::doing(frame, who) {
        return out;
    }
    if let Some((ring, _)) = crate::ring::at_rope(frame, who) {
        use sim_core::ring::RingPhase;
        let other = ring.pair().and_then(|[a, b]| match who {
            w if w == a => Some(b),
            w if w == b => Some(a),
            _ => None,
        });
        return match (ring.phase, other) {
            (RingPhase::Waiting, _) => "is standing in the rope by the Hall yard, waiting for somebody".into(),
            (RingPhase::Bouts, Some(j)) => format!("is in the rope against {}", d.people[j].name),
            (RingPhase::Bouts, None) => "is watching the rope, waiting for a turn".into(),
            (RingPhase::Closed, _) => "is coming away from the rope".into(),
        };
    }
    if let Some(game) = &frame.field_game
        && pose.room == game.room && pose.act == Act::Personal
    {
        if game.waiting == Some((who, pose.start)) {
            return "is waiting to come on at Hill path".into();
        }
        if let Some(&(_, child, _)) = game.touchline.iter().flatten()
            .find(|&&(adult, _, start)| adult == who && start == pose.start)
        {
            return format!("is watching {} from the touchline at Hill path", d.people[child].name);
        }
    }
    if let Some((game, slot)) = crate::field_game::player(frame, who) {
        use sim_core::field_game::{FieldPhase, SIDES};
        return match game.phase {
            FieldPhase::Gathering => "is kicking a ball about at Hill path, hoping for a game".into(),
            FieldPhase::Practice => "had a kick-about at Hill path".into(),
            // Whatever Hill path does to someone after the whistle.
            FieldPhase::Finished if game.called.is_some_and(|c| c.subject == who) => {
                use sim_core::field_game::play::Act as Rite;
                match game.called.unwrap().act {
                    Rite::Toss => "is being thrown in the air at Hill path",
                    Rite::Heap => "is being chased round the pitch at Hill path",
                    Rite::LastKick => "has one last kick at goal, with everybody watching",
                    Rite::Tunnel => "is being clapped off the pitch at Hill path",
                }
                .into()
            }
            FieldPhase::Finished => format!("played for {}", SIDES[game.side(slot)]),
            FieldPhase::Interrupted | FieldPhase::RainedOff => "had a match called off".into(),
            FieldPhase::Play => match crate::field_game::habit(&game, slot) {
                Some(habit) => {
                    format!("is playing for {} at Hill path, and {habit}", SIDES[game.side(slot)])
                }
                None => format!("is playing for {} at Hill path", SIDES[game.side(slot)]),
            },
        };
    }
    if let Some((pursuit, _)) = frame.pursuits.iter().find(|(_, people)| people.contains(&who)) {
        use sim_core::pursuits::Pursuit;
        let activity = match pursuit {
            Pursuit::BoardGame => Some("is playing tic-tac-toe"),
            Pursuit::Cups => Some("is playing dice cups"),
            Pursuit::Range => Some("is practising at the target range"),
            Pursuit::Cooking => Some("is cooking"),
            _ => None,
        };
        if let Some(activity) = activity {
            return format!("{activity} at {}", d.rooms[pose.room].name);
        }
    }
    if let Some(activity) = frame.reach_power.repair_activity(who) {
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
    if let Some(child) = pose.family_care {
        let action = if frame.poses[child].act == Act::Personal {
            "is playing on the floor with"
        } else {
            "is caring for"
        };
        return format!("{action} {} at home", d.people[child].name);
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
            Act::Personal => {
                if let Some(chore) = pose.chore {
                    return format!("is {} at {}", d.chores[chore].verb, room(pose.room));
                }
                if let Some(hobby) = pose.hobby {
                    let hobby = d.hobby_list[hobby].name.to_lowercase();
                    return format!("is enjoying {hobby} at {}", room(pose.room));
                }
                "is taking a break"
            }
            Act::Rest if pose.hall_warming => "is warming up indoors",
            Act::Rest if pose.hall_chair.is_some() => "is taking a seated break",
            Act::Rest if pose.icon_charge_caption == Some("Gone quiet") => {
                "has gone quiet and stood down, waiting for company"
            }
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
/// Keep the newest event ID for Chronicle links.
pub(super) fn repeat(a: &Event, b: &Event) -> bool {
    if a.id == b.id {
        return true;
    }
    if a.room != b.room || a.time.abs_diff(b.time) > 45 {
        return false;
    }
    match (&a.payload, &b.payload) {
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

fn find(events: &[Event], id: u64) -> Option<&Event> {
    events
        .binary_search_by_key(&std::cmp::Reverse(id), |event| std::cmp::Reverse(event.id))
        .ok()
        .map(|index| &events[index])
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

pub(crate) fn cooked_with_favor(e: &Event) -> bool {
    e.system == "chore"
        && e.kind == "begin"
        && e.links
            .iter()
            .any(|link| link.why == sim_core::causes::Why::Custody)
}

pub(crate) fn turning_point(e: &Event) -> bool {
    if e.system == "meetup" && matches!(e.kind.as_str(), "birthday plans" | "birthday outing") {
        return true;
    }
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
    let mut storm_stages = HashSet::new();
    let mut groups = HashSet::new();
    let mut repaid = HashSet::new();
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
        let section = match (e.system.as_str(), e.kind.as_str()) {
            // Most days hold twenty walks to return a favor and few end in
            // it. The favor repaid is the story.
            ("utility", "choose") => continue,
            // A neighbour coming back to an older resident who fed them,
            // and the favour returned for it, lead; the supper itself and
            // the knocks at the door stay quiet local news.
            ("welcome", "checked in") => Highlights,
            ("welcome", _) => Local,
            // An island fashion: the first one cut, and the first time it
            // reaches another settlement, lead. Each ordinary uptake and each
            // one folded away is local; a resident passing on it stays in
            // their own thread and inspector, so News is not a list of noes.
            // What the observer set going is the observer's own news.
            ("spirit", "whisper" | "meal" | "pointed out" | "sent another" | "took the other end") => Highlights,
            ("spirit", _) => Local,
            ("social", "accepted") if welcome_supper(events, e).is_some() => Highlights,
            ("social", _) if turning_point(e) => Highlights,
            ("social", "accepted") if matches!(e.payload, Payload::Exchange { aid:Some(_), .. })
                && lead_in(events,e).is_some() => Highlights,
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
                "chat" | "question" | "appreciate" | "disagree" | "belated birthday" => continue,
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
            ("family", "birth" | "made plans" | "first game")
            // Keep the answer and the first evening, skipping routine evenings.
            | ("romance", "mutual interest" | "declined" | "first evening" | "confided" | "still friends")
            | ("birthday", "invited" | "held" | "missed" | "called off" | "remembered" | "belated")
            | (
                "visit",
                "meeting planned" | "welcomed" | "rescheduled" | "invited" | "lapsed",
            ) => Highlights,
            // Setting out and the crossing are steps on the way to the welcome.
            ("visit", "departed" | "ferry") => Local,
            ("visit", "arrived") => Arrivals,
            ("ferry", "out of service" | "waiting for part" | "installing" | "restored" | "changed plans" | "turned back" | "went around") => Highlights,
            // A store hand starting a stack alone is local; a neighbour
            // joining it and the two finishing it are the story.
            ("freight", "stacking") => Local,
            // The truck being loaded, unloaded and driven home empty are steps
            // of a delivery News already tells. Each resident who changed
            // shift or plans around a closure is told once, by the closure.
            ("freight", "loading" | "returning" | "unloading" | "shop shortage")
            | ("power", "changed shift") => continue,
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
                "housing" | "freight" | "power",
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
            (sim_core::tug::OFFER, "won" | "level") => Highlights,
            (sim_core::tug::OFFER, "strain" | "pull" | "heap" | "held") => Local,
            // A rope laid out, a latecomer and a rope nobody took.
            (sim_core::tug::OFFER, _) => continue,
            (sim_core::ring::OFFER, "closed" | "taken up") => Highlights,
            (sim_core::ring::OFFER, "gathering" | "bout") => Local,
            (sim_core::ring::OFFER, _) => continue,
            (sim_core::field_game::OFFER, "won" | "draw" | "canceled" | "practice") => Highlights,
            (sim_core::field_game::OFFER, "kickoff" | "level" | "knock") => Local,
            (sim_core::field_game::OFFER, "trip" | "tail" | "dummy" | "foul" | "dive" | "unpunished") => Local,
            // What Hill path does after the whistle: a first, a change or
            // somebody dropped is news; the custom kept is for the pitch.
            (sim_core::field_game::OFFER, "rite born" | "rite changed" | "rite dropped" | "rite away") => {
                Highlights
            }
            (sim_core::field_game::OFFER, kind) if kind.starts_with("rite") => Local,
            // Each goal is for whoever is watching the pitch.
            (sim_core::field_game::OFFER, _) => continue,
            ("supply", "drive")
            | (sim_core::table_game::OFFER, "won" | "unfinished") => {
                Highlights
            }
            (sim_core::freighter::SYSTEM, _) => Highlights,
            // The noon game and a note home are the school's news; the bell
            // and a late arrival are for whoever lives nearby.
            (sim_core::school::SYSTEM, sim_core::school::RECESS | sim_core::school::NOTE_HOME | sim_core::school::SHOWN) => Highlights,
            (sim_core::school::SYSTEM, _) => Local,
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
            // The daily wind notice, a soak, a wash and who had which tool
            // are routine.
            ("weather", "ferry outlook") | ("wash house", _) | ("work", "tool duty")
            | ("home", "wash started" | "wash finished") => continue,
            ("home", "room taken" | "wash deferred") => Local,
            ("lost", "asked" | "set down") => Local,
            (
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
            ("lost", _)
            | ("resources", "could not launch") => Highlights,
            ("social", "quarrel" | "feud" | "care")
            | ("skills", "demonstrated" | "practiced" | "learned")
            | ("health", "ill")
            | ("vessel", "fault")
            | ("work", "dark") => Highlights,
            // A corner made over for someone (`sim_core::nook`): making up
            // one's mind is private, and the words after are told with the
            // finding. Someone out working on it who has told nobody why,
            // and what the other did on finding it, lead.
            // Someone not where they always are, and a regular who noticed
            // (`sim_core::habits`). The asking is told by the talk itself.
            (sim_core::habits::SYSTEM, "missed") => Highlights,
            (sim_core::habits::SYSTEM, _) => continue,
            (sim_core::nook::SYSTEM, "begun" | "told" | "answered") => continue,
            (sim_core::nook::SYSTEM, _) => Highlights,
            // A told grounding and the repair that answered it.
            ("social", "harbor account") => Highlights,
            ("social", "shared supper") => continue,
            // A bowl carried across to someone who went without is a choice
            // somebody made; taking it from the table is the step before.
            ("kitchen", "carried a bowl" | "bot brought a bowl" | "bot spilled a bowl") => Highlights,
            // The street's answer to a bot that drives into people.
            // One of the island's own bots on an ordinary round.
            ("street", "bot bumped" | "bot round") => Local,
            // An ordinary first nod and a wave that was not seen are the
            // lane's small change; what they add up to leads (`passing`).
            ("street", "first nod" | "not seen") => Local,
            ("street", _) => Highlights,
            // So is a bowl given up to someone else at the table, or split
            // with them. An offer that was refused is local colour.
            ("kitchen", "gave up a bowl" | "split a bowl") => Highlights,
            ("kitchen", "offered a bowl") => Local,
            // A pot that caught cost the table servings, and one that went
            // exactly right is rare: both lead. Too much salt, and what a
            // diner said about any of them, are local colour.
            ("kitchen", "pot caught" | "pot fine") => Highlights,
            ("kitchen", "praised the pot" | "remarked on the pot") => Local,
            // A plan to meet: the asking and an ordinary meeting are local
            // colour. Someone left waiting, the apology after, and a second
            // try kept are what lead.
            (sim_core::trek::SYSTEM, "alarm raised" | "found" | "came home") => Highlights,
            (sim_core::trek::SYSTEM, "idea" | "set out" | "held up") => Local,
            (sim_core::trek::SYSTEM, _) => continue,
            ("meetup", "stood up" | "said sorry" | "birthday plans" | "birthday outing") => Highlights,
            ("meetup", "met") if e.detail.contains("had promised") => Highlights,
            // The asking is under Coming up; an ordinary meeting kept is routine.
            ("meetup", "made" | "met") => continue,
            ("meetup", _) => Local,
            // Only a big fish makes the news, landed or lost.
            (sim_core::angling::SYSTEM, "landed a big one" | "lost a big one") => Highlights,
            (sim_core::angling::SYSTEM, _) => continue,
            ("kitchen", _) => continue,
            ("vessel", "mend")
                if matches!(e.payload, Payload::Mend { .. }) && !e.parents.is_empty() =>
            {
                Highlights
            }
            ("resources", "rough_seas") => Highlights,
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
            !ferry_status,
            !turning_point(event),
        )
    });
    rows.truncate(limit);
    rows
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
            .color(crate::theme::PARCHMENT),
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
        | ("romance", "mutual interest" | "declined" | "first evening" | "confided" | "still friends")
        | ("family", "birth" | "made plans" | "first game")
        | ("birthday", "held" | "missed" | "called off" | "belated")
        | ("visit", "welcomed")
        | ("power", "outage" | "restored")
        | ("vessel", "fault")
        | ("spirit", "meal")
        | ("kitchen", "thanked the cook" | "carried a bowl" | "gave up a bowl" | "split a bowl")
        | ("kitchen", "bot brought a bowl")
        | ("street", "belled the bot" | "sent the bot home" | "bell came off" | "mended the bot" | "fitted the bot" | "decorated the bot" | "wheeled the bot home" | "wiped the bot down" | "washed the bot" | "told the bot of a find" | "took in the bot’s find" | "bot went through a wall" | "found the hole in the shed" | "bot owned up" | "bot would not mend the wall" | "mended the wall together" | "mended the wall alone")
        | ("kitchen", "pot caught" | "pot fine" | "praised the pot")
        | ("meetup", "stood up" | "said sorry" | "birthday plans" | "birthday outing")
        | (sim_core::angling::SYSTEM, "landed a big one" | "lost a big one")
        | ("welcome", "checked in")
        | ("nature", "observed")
        | ("clinic", "seen" | "rider call")
        | (sim_core::target_range::OFFER, "finished" | "cleared the board")
        | (sim_core::field_game::OFFER, "won" | "draw")
        | (sim_core::tug::OFFER, "won")
        | (sim_core::ring::OFFER, "closed")
        | (sim_core::cups::OFFER, "won")
        | (sim_core::table_game::OFFER, "won") => true,
        ("weather", "forecast" | "damage" | "aftermath") => true,
        (sim_core::freighter::SYSTEM, _) => true,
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
    if matches!(e.payload, Payload::Weather { .. }) {
        return e.detail.clone();
    }
    // A plan to meet is written as a whole sentence where it happens.
    if e.system == sim_core::trek::SYSTEM
        || e.system == "meetup"
        || e.system == sim_core::angling::SYSTEM
        || e.system == sim_core::habits::SYSTEM
    {
        return e.detail.clone();
    }
    // A pot's own sentence already names the cook, the dish and the catch.
    if e.system == "kitchen" {
        return match e.detail.split_once(": ") {
            Some((thanks, _)) if e.kind == "thanked the cook" => format!("{thanks}."),
            _ => e.detail.clone(),
        };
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
            "birthday" | "visit" | "power"
            | "family" | "ferry" | "welcome",
            _,
            _,
        )
        | ("clinic", _, _)
        | ("resources", "landed catch" | "could not launch" | "rough_seas", _)
        | ("nature", "observed" | "missed sighting", _)
        | ("weather", "ferry outlook", _)
        | ("wash house", _, _)
        | (
            sim_core::table_game::OFFER
            | sim_core::cups::OFFER
            | sim_core::field_game::OFFER
            | sim_core::tug::OFFER
            | sim_core::ring::OFFER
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
        ("romance", "declined" | "first evening" | "confided" | "still friends", _) | ("social", "shared supper", _) => e.detail.clone(),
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
        (
            "tool-checkout" | "housing" | "home",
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
        ("production", "preserved catch" | "cured kelp" | "curing delayed" | "smoked fish", _)
        | (sim_core::freighter::SYSTEM, _, _)
        | (sim_core::school::SYSTEM, _, _) => e.detail.clone(),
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
            Payload::LostFound { .. } => e.detail.clone(),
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
