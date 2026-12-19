//! Plain words for a resident's last decision: what they chose, what it beat,
//! and which of their needs pushed it. It only reads the options the
//! simulation kept when the resident chose (`Agent::weighed`).

use sim_core::{Act, Agent, Content, GaveWay, Plan};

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
        Act::Rest => format!("rest {at}"),
        Act::Fetch => format!("fetch a material from {room}"),
        Act::Supply => format!("carry a part by way of {room}"),
        Act::Talk => match peer {
            Some(n) => format!("talk with {n}"),
            None => "talk".into(),
        },
        Act::Personal => {
            if let Some(e) = o.errand.and_then(|k| d.errands.get(k)) {
                format!("{} {at}", e.name)
            } else if let Some(c) = o.chore.and_then(|k| d.chores.get(k)) {
                format!("{} {at}", c.name)
            } else if let Some(n) = peer {
                format!("go back to {room} to see {n}")
            } else if o.to == p.home {
                "pass the time at home".into()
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

/// One caption line for the resident in the world: "chose: eat at Bay Cafe",
/// marked when the wind bulletin is what tipped it.
pub fn caption(d: &Content, who: usize, a: &Agent) -> Option<String> {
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

#[test]
fn a_decision_reads_as_choice_and_runners_up() {
    let mut sim = sim_core::Sim::new(42, sim_core::VILLAGE);
    sim.advance(8 * 60);
    let d = &sim.state().data;
    let (who, a) = (0..d.people.len())
        .map(|i| (i, sim.get(i)))
        .find(|(_, a)| a.weighed.len() >= 2)
        .expect("someone has weighed two options by 08:00");
    let lines = account(d, who, a);
    assert!(lines.windows(2).all(|w| w[0].1 >= w[1].1), "{lines:?}");
    assert!(
        lines.iter().all(|(t, _)| !t.contains("Plan {")),
        "{lines:?}"
    );
    assert!(caption(d, who, a).unwrap().starts_with("chose: "));
}
