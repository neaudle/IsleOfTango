//! Plain words for why a resident is doing what they are doing.

use sim_core::{Act, Agent, Content, CounterFallback, Need};

/// A word for what someone is doing, as a gerund: "Resting".
pub fn act_word(act: Act) -> &'static str {
    match act {
        Act::Eat => "Eating",
        Act::Sleep => "Sleeping",
        Act::Service => "Recharging",
        Act::Work => "Working",
        Act::MendBoat => "Mending a skiff",
        Act::Rest => "Resting",
        Act::Talk => "Talking",
        Act::Travel => "Walking",
        Act::Personal => "Passing the time",
        Act::Assist => "Helping",
        Act::Wake => "Waking up",
        Act::Wait => "Waiting",
        Act::Fetch | Act::Supply => "Running an errand",
    }
}


/// The plan names the destination of the outing. The target is only this leg.
pub(crate) fn favor_origin<'a>(
    choice: &sim_core::Event,
    mut lookup: impl FnMut(u64) -> Option<&'a sim_core::Event>,
) -> Option<&'a sim_core::Event> {
    use sim_core::Payload;
    let Payload::Decision(plan) = &choice.payload else {
        return None;
    };
    if plan.act != Act::Personal || choice.room == plan.to || plan.peer.is_none() {
        return None;
    }
    choice
        .parents
        .iter()
        .filter_map(|&id| lookup(id))
        .find(|origin| {
            origin.system == "social"
                && origin.kind == "accepted"
                && origin.room == plan.to
                && choice.time.saturating_sub(origin.time) >= 1440
                && matches!(&origin.payload, Payload::Exchange { aid: Some(aid), .. }
                if !aid.repayment && aid.recipient == choice.actor && Some(aid.helper) == plan.peer)
        })
}

pub(crate) fn favor_caption(d: &Content, origin: &sim_core::Event, helper: usize) -> String {
    format!(
        "{} helped at {} on day {} at {:02}:{:02}",
        d.people[helper].name,
        d.rooms[origin.room].name,
        origin.time / 1440 + 1,
        origin.time % 1440 / 60,
        origin.time % 60
    )
}

pub(crate) fn live_favor_choice(pose: &crate::bridge::Pose, choice: &sim_core::Event) -> bool {
    pose.act == Act::Travel
        && pose.decided == choice.time
        && matches!(&choice.payload, sim_core::Payload::Decision(plan) if plan.to == pose.dest)
}


/// Only reasons attached to the active plan or already-started action belong
/// here. Last decision scores can outlive the activity they were recorded for.
pub fn decision_reason(d: &Content, who: usize, a: &Agent) -> Option<String> {
    if a.act == Act::Travel
        && let Some(plan) = a.plan.as_ref().filter(|plan| plan.is_amends_visit())
        && let Some(peer) = plan.peer
    {
        return Some(format!("Going to make peace with {}.", d.people[peer].name));
    }
    if a.act == Act::Travel
        && let Some(plan) = a.plan.as_ref().filter(|plan| plan.is_whisper())
        && let Some(peer) = plan.peer
    {
        return Some(format!(
            "Going to find {}, on the thought you whispered.",
            d.people[peer].name
        ));
    }
    let reason = if a.act == Act::Travel {
        a.plan.as_ref()?.why.as_ref()?
    } else {
        let active = a.activity_reason.as_ref()?;
        if active.act != a.act || active.start != a.start {
            return None;
        }
        &active.reason
    };
    if let Some(room) = reason.passed_over_route {
        if let Some(barrier) = reason.route_barrier {
            return Some(barrier.describe(d, room));
        }
        return Some(format!(
            "There was no permitted route to {}.",
            d.rooms[room].name
        ));
    }
    if a.gave_way.is_some() && a.weighed.first().and_then(|plan| plan.why.as_ref()) == Some(reason)
    {
        return Some("The wind bulletin changed their plans.".into());
    }
    if let Some(fallback) = reason.counter_fallback {
        let name = |counter: usize| &d.rooms[d.objects[counter].room].name;
        return Some(match fallback {
            CounterFallback::BelievedClosed(counter) => {
                format!("They believed {} was closed.", name(counter))
            }
            CounterFallback::SoldOut(counter) => format!("{} sold out.", name(counter)),
            CounterFallback::Shut(counter) => format!("{} was unstaffed.", name(counter)),
            CounterFallback::RunningLow(counter) => {
                format!("They saw that {} was running low on meals.", name(counter))
            }
            CounterFallback::RecentlyUnavailable(counter) => {
                format!("{} was unavailable when they last tried it.", name(counter))
            }
        });
    }
    // Which room at home, and why: a wash, a quiet bedroom, a taken room.
    if let Some(choice) = &reason.room_choice {
        return Some(choice.clone());
    }
    let destination = if a.act == Act::Travel {
        a.plan.as_ref().filter(|p| p.act == Act::Eat).map(|p| p.to)
    } else {
        (a.act == Act::Eat).then_some(a.room)
    };
    if let Some(room) = destination
        && d.rooms[room].key == "bay-bakery"
        && let Some(item) = d.favorite_dish(who, a)
        && d.objects
            .iter()
            .any(|o| o.room == room && o.resolved_meals.contains(&item))
    {
        return Some(format!(
            "The bakery serves their favorite, {}.",
            d.items[item].name
        ));
    }
    Some(
        match reason.need {
            Need::Food => "They needed a meal.",
            Need::Sleep => "They needed sleep.",
            Need::Ease => "They needed relief.",
            Need::Company => "They were seeking company.",
            Need::Play => "They were making time for leisure.",
            Need::Order => "They were tending to chores.",
            Need::Upkeep => "They needed to recharge.",
            Need::Purpose => return None,
        }
        .into(),
    )
}


/// The wind for the header: "12 km/h", plus "bulletin 50 km/h" when one is in force.
pub fn wind_label(now: u64, bulletin: Option<u64>) -> String {
    match bulletin {
        Some(b) => format!("{now} km/h (bulletin {b} km/h)"),
        None => format!("{now} km/h"),
    }
}
