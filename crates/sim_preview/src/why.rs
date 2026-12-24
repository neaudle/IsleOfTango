//! Plain words for a resident's last decision: what they chose, what it beat,
//! and which of their needs pushed it. The active plan or activity provides
//! the story, and the retained options provide the diagnostics.

use sim_core::{Act, Agent, Content, CounterFallback, GaveWay, Need, Plan};

/// What one weighed option amounts to, as a short phrase: "eat at Bay Cafe".
pub fn phrase(d: &Content, who: usize, o: &Plan) -> String {
    let p = &d.people[who];
    let room = if o.to == p.home {
        "home".to_string()
    } else {
        d.rooms[o.to].name.clone()
    };
    let at = if o.to == p.home {
        "at home".to_string()
    } else {
        format!("at {room}")
    };
    let peer = o
        .peer
        .and_then(|j| d.people.get(j))
        .map(|q| q.name.as_str());
    match o.act {
        Act::Eat if o.packed.is_some() => "eat what they carry".into(),
        Act::Eat => format!("eat {at}"),
        Act::Sleep => format!("sleep {at}"),
        Act::Service => format!("recharge {at}"),
        Act::Work => format!("work {at}"),
        Act::Rest if d.room_use(o.to) == sim_core::RoomUse::Bathroom => format!("wash {at}"),
        Act::Rest => format!("rest {at}"),
        Act::Fetch => format!("fetch a material from {room}"),
        Act::MendBoat => format!("mend a grounded skiff {at}"),
        Act::Supply => format!("carry a part by way of {room}"),
        Act::Talk => match peer {
            Some(n) => format!("talk with {n}"),
            None => "talk".into(),
        },
        Act::Personal
            if o.why
                .as_ref()
                .is_some_and(|why| why.provider == sim_core::ecology::WILDWATCH) =>
        {
            format!("look for wildlife {at}")
        }
        Act::Personal => {
            match o.why.as_ref().map(|why| why.provider.as_str()) {
                Some(sim_core::exercise::OFFER) => return format!("exercise {at}"),
                Some(sim_core::target_range::OFFER) => {
                    return format!("visit the target range {at}");
                }
                Some(sim_core::field_game::OFFER) => return format!("play football {at}"),
                Some(sim_core::table_game::OFFER) => {
                    return format!("play noughts and crosses {at}");
                }
                Some(sim_core::ecology::HUNT) => return format!("take the licensed hunt {at}"),
                Some(sim_core::ecology::RETURN) => return "bring the hare home for supper".into(),
                Some(sim_core::welcome::INVITE) => {
                    return match peer {
                        Some(n) => format!("knock at {n}'s door to ask them round for supper"),
                        None => format!("call at a door {at}"),
                    };
                }
                Some(sim_core::welcome::FETCH) => {
                    return "fetch supper from the larder at home".into();
                }
                Some(sim_core::welcome::SUPPER) => {
                    return match peer {
                        Some(n) => format!("share supper with {n} {at}"),
                        None => format!("share supper {at}"),
                    };
                }
                Some(sim_core::welcome::CHECK_IN) => {
                    return match peer {
                        Some(n) => format!("look in on {n}, who shared supper with them"),
                        None => format!("look in on a neighbour {at}"),
                    };
                }
                Some(sim_core::trends::CUT) => {
                    return format!(
                        "cut a sailcloth neckerchief {at}, like the ones they have seen"
                    );
                }
                Some(sim_core::NEIGHBOURLY_CALL) => {
                    return match peer {
                        Some(n) => format!("call at {n}'s door with a neighbour's name"),
                        None => format!("call at a door {at}"),
                    };
                }
                _ => {}
            }
            if let Some(e) = o.errand.and_then(|k| d.errands.get(k)) {
                format!("{} {at}", e.name)
            } else if let Some(c) = o.chore.and_then(|k| d.chores.get(k)) {
                match (c.kind.as_str(), peer) {
                    ("keepsake", Some(n)) => format!("show {n} a keepsake {at}"),
                    _ => format!("{} {at}", c.name),
                }
            } else if let Some(n) = peer {
                format!("go back to {room} to see {n}")
            } else if o.to == p.home {
                "potter about at home".into()
            } else {
                format!("spend time at {room}")
            }
        }
        other => format!("{other:?} {at}").to_lowercase(),
    }
}

/// The need that weighs most on this kind of choice, as it stands now.
pub fn pressure(a: &Agent, act: Act) -> Option<String> {
    Some(match act {
        Act::Eat => format!("hunger {}", a.hunger),
        Act::Sleep | Act::Service => format!("fatigue {}", a.fatigue),
        Act::Rest => format!("strain {}  fatigue {}", a.strain, a.fatigue),
        Act::Personal | Act::Talk => format!("mood {}", a.mood),
        _ => return None,
    })
}

/// The portion in their hands, not the dish from an earlier plan that might have run out.
pub fn active_meal_caption(d: &Content, who: usize, a: &Agent) -> Option<String> {
    if a.act == Act::Eat
        && let Some(dish) = a.packed.and_then(|item| d.items.get(item))
    {
        let favorite = d.favorite_dish(who, a) == a.packed;
        return Some(format!(
            "Eating {}{}",
            dish.name,
            if favorite { " · favorite" } else { "" }
        ));
    }
    None
}

/// One caption line for the resident in the world: "chose: eat at Bay Cafe",
/// marked when the wind bulletin is what tipped it.
pub fn caption(d: &Content, who: usize, a: &Agent) -> Option<String> {
    if let Some(meal) = active_meal_caption(d, who, a) {
        return Some(meal);
    }
    if a.chore_run
        .is_some_and(|k| d.chores[k].key == sim_core::plate::BERRY_RYE_RECIPE)
    {
        return Some(
            match a.berry_rye_recipe {
                Some(sim_core::plate::BerryRyeRecipe::Tried) => {
                    "Trying berry preserve in rye porridge"
                }
                _ => "Cooking berry rye porridge",
            }
            .into(),
        );
    }
    if a.act == Act::Personal
        && let Some(chore) = a.chore_run.and_then(|k| d.chores.get(k))
        && chore.kind == "cook"
        && let Some(dish) = d.favorite_dish(who, a)
        && chore.produces.iter().any(|p| p.item_id == dish)
    {
        return Some(format!("Cooking {} · favorite", d.items[dish].name));
    }
    a.weighed.first().map(|o| {
        let tag = if a.gave_way.is_some() {
            "  (wind bulletin)"
        } else {
            ""
        };
        format!("chose: {}{tag}", phrase(d, who, o))
    })
}

/// What the bulletin talked the resident out of at the last decision.
pub fn changed(d: &Content, who: usize, a: &Agent) -> Option<String> {
    let GaveWay {
        act,
        to,
        wind_kmh,
        limit,
    } = a.gave_way?;
    let put_off = Plan {
        why: None,
        act,
        to,
        peer: None,
        score: 0,
        packed: None,
        errand: None,
        chore: None,
        visit: None,
    };
    Some(format!(
        "Changed plans: the bulletin gives {wind_kmh} km/h, over the ferry's {limit}, so they did not {}",
        phrase(d, who, &put_off)
    ))
}

/// The decision as lines: the choice first, then each option it beat with
/// the margin it beat it by.
pub fn account(d: &Content, who: usize, a: &Agent) -> Vec<(String, i32)> {
    a.weighed
        .iter()
        .map(|o| (phrase(d, who, o), o.score))
        .collect()
}

/// Whether the wind bulletin is what ruled this option out.
pub fn vetoed(a: &Agent, o: &Plan) -> bool {
    a.gave_way.is_some_and(|g| g.act == o.act && g.to == o.to)
}

/// A runner-up as one line: "beat: rest at home (by 3)", or, when the wind
/// bulletin ruled it out, "ruled out by the wind bulletin" with no margin.
pub fn runner_up_line(text: &str, margin: i32, vetoed: bool) -> String {
    if vetoed {
        format!("{text}: ruled out by the wind bulletin")
    } else {
        format!("beat: {text} (by {margin})")
    }
}

/// Every option after the choice, as a ready-to-print line.
pub fn runner_up_lines(d: &Content, who: usize, a: &Agent) -> Vec<String> {
    let Some(best) = a.weighed.first() else {
        return vec![];
    };
    a.weighed
        .iter()
        .skip(1)
        .map(|o| runner_up_line(&phrase(d, who, o), best.score - o.score, vetoed(a, o)))
        .collect()
}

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

/// Name the activity actually in progress, not the resident's next plan.
fn live_activity(d: &Content, a: &Agent) -> String {
    if let Some(exercise) = sim_core::exercise::active(a) {
        return exercise.caption().into();
    }
    if a.act == Act::Personal {
        if let Some(chore) = a.chore_run.and_then(|k| d.chores.get(k)) {
            // A keepsake is shown to someone: say who.
            if chore.kind == "keepsake"
                && let Some(j) = a.task.as_ref().and_then(|t| t.with)
                && let Some(q) = d.people.get(j)
            {
                return format!("Showing {} a keepsake", q.name);
            }
            let mut verb = chore.verb.chars();
            return verb
                .next()
                .map(|c| c.to_uppercase().chain(verb).collect())
                .unwrap_or_default();
        }
        if let Some(errand) = a.errand.and_then(|k| d.errands.get(k)) {
            return errand.name.clone();
        }
        if let Some(hobby) = a.session.and_then(|k| d.hobby_list.get(k)) {
            return hobby.name.clone();
        }
    }
    if a.act == Act::Rest && d.room_use(a.room) == sim_core::RoomUse::Bathroom {
        return "Washing up".into();
    }
    act_word(a.act).into()
}

/// The progress bar times this leg or activity, not the whole outing. A
/// boat leg is the kernel's voyage, never guessed from the resident alone.
pub fn progress_label(d: &Content, a: &Agent, voyage_caption: Option<String>, left: u64) -> String {
    let here = &d.rooms[a.room].name;
    if let Some(caption) = voyage_caption {
        format!("{caption} · {left} min left")
    } else if a.act == Act::Travel && a.target != a.room {
        let there = &d.rooms[a.target].name;
        if d.ferry_between(a.room, a.target).is_some() {
            let district = &d.settlements[d.district(a.target)].name;
            format!("Ferry to {district} · {left} min left")
        } else {
            format!("Heading to {there} · {left} min left")
        }
    } else if a.counter_wait.is_some() {
        format!("Waiting for a seat at the {here} counter")
    } else if let Some(wait) = a.crowd_wait {
        if d.ferry_between(a.room, wait.next).is_some() {
            format!("Waiting to board the ferry · checks again in {left} min")
        } else {
            let next = &d.rooms[wait.next].name;
            format!("Waiting for space to enter {next} · checks again in {left} min")
        }
    } else if let Some(exercise) = sim_core::exercise::active(a) {
        format!("{} · {left} min left", exercise.caption())
    } else {
        let activity = live_activity(d, a);
        format!("{activity} at {here} · {left} min left")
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

pub fn trip_destination(d: &Content, who: usize, a: &Agent) -> String {
    let Some(plan) = &a.plan else {
        return "Destination unrecorded".into();
    };
    let purpose = match plan.act {
        Act::Eat => " to eat",
        Act::Work => " to work",
        Act::Sleep => " to sleep",
        Act::Service => " to recharge",
        Act::Rest if d.room_use(plan.to) == sim_core::RoomUse::Bathroom => " to wash",
        Act::Rest => " to rest",
        Act::Talk => {
            return format!(
                "Going to {} to {}",
                d.rooms[plan.to].name,
                phrase(d, who, plan)
            );
        }
        Act::MendBoat => " to mend a skiff",
        Act::Fetch => " to fetch a material",
        _ => "",
    };
    format!("Going to {}{purpose}", d.rooms[plan.to].name)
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
            Need::Purpose if reason.provider == "work" => "They were going about their work.",
            Need::Purpose if reason.provider == "queued" => "They were continuing their plan.",
            Need::Company => "They were seeking company.",
            Need::Play => "They were making time for leisure.",
            Need::Order => "They were tending to chores.",
            Need::Upkeep => "They needed to recharge.",
            Need::Purpose => return None,
        }
        .into(),
    )
}

/// Failures describe a failed attempt rather than the reason to start it.
pub fn blocked_action(detail: &str) -> &'static str {
    match detail {
        "could not catch them at work to make amends" => {
            "They couldn't catch the other resident at work."
        }
        "no apology due now" => "They no longer had an apology to make.",
        "no permitted route" => "There was no permitted route.",
        "the working apron is closed" => "The working apron was closed.",
        "the Lantern Bay ferry gangway is broken" => "The ferry gangway was broken.",
        "full room" => "There was no room at the next stop.",
        "ferry suspended by wind" => "Wind suspended the ferry.",
        "ferry at capacity" => "The ferry was full.",
        "no boat ready" => "No boat was ready.",
        "too rough to put out" => "The water was too rough to set out.",
        "no seat or meal" => "A seat or a meal was unavailable.",
        "counter line full" => "The line at the counter was full.",
        "gave up waiting for a counter seat" => "They left the line after waiting for a seat.",
        detail if detail.starts_with("counter closed:") => "The meal counter was closed.",
        _ => "The attempt was blocked. See Diagnostics for details.",
    }
}

/// The wind for the header: "12 km/h", plus "bulletin 50 km/h" when one is in force.
pub fn wind_label(now: u64, bulletin: Option<u64>) -> String {
    match bulletin {
        Some(b) => format!("{now} km/h (bulletin {b} km/h)"),
        None => format!("{now} km/h"),
    }
}
