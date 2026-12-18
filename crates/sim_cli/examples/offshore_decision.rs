//! Bounded, read-only observation of offshore travel. Run with:
//! cargo run --release -p sim_cli --example offshore_decision
use sim_core::{Act, Payload, Portal, Sim, VILLAGE};

fn main() {
    let mut sim = Sim::new(42, VILLAGE);
    let mut last = 0;
    let (mut arrival, mut refusal) = (false, false);
    for minute in 1..=30 * 1440 {
        // A failure clears the plan; retain the preceding minute's live plan.
        let plans: Vec<_> = (0..VILLAGE).map(|i| sim.get(i).plan.clone()).collect();
        sim.advance(minute);
        for e in sim.state().events.iter().filter(|e| e.id > last) {
            let plan = plans[e.actor].as_ref();
            let offshore =
                plan.is_some_and(|p| matches!(sim.state().data.rooms[p.to].portal, Portal::Sea));
            let reached = offshore
                && plan.is_some_and(|p| p.to == e.room)
                && matches!(
                    e.payload,
                    Payload::Activity {
                        act: Act::Travel,
                        ..
                    }
                )
                && sim.weather().wind_kmh <= 20;
            let refused = offshore && e.kind == "failed" && e.detail == "too rough to put out";
            if (reached && !arrival) || (refused && !refusal) {
                let a = sim.get(e.actor);
                let issued = sim.bulletin_issued();
                let plan = plan.unwrap();
                println!(
                    "seed 42 minute {} event #{} resident {} ({}) at {} (room {}): {}. Wind {} km/h; heard issue {}, current issue {} (current: {}). Parents {:?}",
                    e.time,
                    e.id,
                    e.actor,
                    sim.state().data.people[e.actor].name,
                    sim.state().data.rooms[e.room].name,
                    e.room,
                    if reached {
                        "completed travel to the grounds"
                    } else {
                        "attempt refused: too rough to put out"
                    },
                    sim.weather().wind_kmh,
                    a.heard,
                    issued,
                    issued > 0 && a.heard >= issued,
                    e.parents
                );
                println!(
                    "  In-progress {:?} plan to {} (room {}), score {}.",
                    plan.act,
                    sim.state().data.rooms[plan.to].name,
                    plan.to,
                    plan.score
                );
                arrival |= reached;
                refusal |= refused;
            }
        }
        last = sim.state().stats.events;
        if arrival && refusal {
            break;
        }
    }
    assert!(
        arrival && refusal,
        "seed 42 must show both outcomes with offshore plans within 30 days"
    );
    println!(
        "Bulletin status is an observation, not the cause of either outcome. Failure records no intended destination."
    );
}

#[cfg(test)]
mod tests {
    #[test]
    fn seed_42_shows_arrival_and_refusal_with_offshore_plans() {
        super::main();
    }
}
