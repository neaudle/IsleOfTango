use sim_core::{Act, Event, Outcome, Payload, Sim};

#[test]
fn a_witness_asks_again_when_the_first_neighbor_is_busy() {
    let mut evidence = Vec::<Event>::new();
    for (busy, expected) in [(true, "Tess Pike"), (false, "Eva Holt")] {
        let (mut sim, arrival) = Sim::harbor_help_scene(42, busy);
        let who = |name: &str| {
            sim.state()
                .data
                .people
                .iter()
                .position(|p| p.name == name)
                .unwrap()
        };
        let (passenger, witness, eva, helper, bystander) = (
            who("Min Wu"),
            who("Ray Watt"),
            who("Eva Holt"),
            who(expected),
            who("Sky Jain"),
        );
        let item = sim
            .state()
            .data
            .items
            .iter()
            .position(|m| m.key == "urchin-kelp-roll")
            .unwrap();
        assert_eq!(sim.get(passenger).act, Act::Travel);
        assert_eq!(sim.get(helper).inventory[item].count, 1);
        let trust = sim.get(passenger).bonds.get(&helper).map_or(0, |b| b.trust);
        sim.advance(arrival);
        let events: Vec<_> = sim
            .state()
            .events
            .iter()
            .filter(|e| e.system == "harbor-help")
            .collect();
        let kinds: Vec<_> = events.iter().map(|e| e.kind.as_str()).collect();
        if busy {
            assert_eq!(kinds, ["asked", "refused", "asked", "handoff"]);
            assert_eq!(
                (events[1].actor, events[1].outcome),
                (eva, Outcome::Refused)
            );
            assert!(events[1].detail.contains("still on shift"));
            assert_eq!(sim.get(eva).act, Act::Work);
            assert_eq!(sim.get(eva).inventory[item].count, 1);
        } else {
            assert_eq!(kinds, ["asked", "handoff"]);
        }
        let failure = sim
            .state()
            .events
            .iter()
            .find(|e| e.actor == passenger && e.detail == "ferry suspended by wind")
            .unwrap();
        assert!(events[0].parents.contains(&failure.id));
        for pair in events.windows(2) {
            assert!(pair[1].parents.contains(&pair[0].id));
        }
        assert_eq!((events[0].actor, events[0].peer), (witness, Some(eva)));
        let [ask, handoff] = events[events.len() - 2..] else {
            unreachable!()
        };
        assert_eq!((ask.actor, ask.peer), (witness, Some(helper)));
        assert_eq!((handoff.actor, handoff.peer), (helper, Some(passenger)));
        assert!(
            matches!(handoff.payload, Payload::HarborHelp { stranded, item: meal } if stranded == passenger && meal == item)
        );
        assert_eq!(handoff.room, sim.get(passenger).room);
        assert_eq!(handoff.room, sim.get(helper).room);
        assert_ne!(handoff.room, sim.get(bystander).room);
        assert_eq!(sim.get(bystander).inventory[item].count, 1);
        assert_eq!(sim.get(helper).inventory[item].count, 0);
        assert_eq!(sim.get(passenger).inventory[item].count, 1);
        assert_eq!(sim.get(passenger).act, Act::Eat);
        assert!(sim.get(passenger).bonds[&helper].trust > trust);

        let hunger = sim.get(passenger).hunger;
        sim.advance(sim.get(passenger).end);
        assert_eq!(sim.get(passenger).inventory[item].count, 0);
        assert!(sim.get(passenger).hunger < hunger);
        if busy {
            evidence.extend(sim.state().events.iter().cloned());
        }
    }
    if let Some(path) = std::env::var_os("HARBOR_HELP_EVENT_TRACE") {
        use std::io::Write;
        let path = std::path::PathBuf::from(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut out = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
        for event in evidence {
            serde_json::to_writer(&mut out, &event).unwrap();
            writeln!(out).unwrap();
        }
        out.flush().unwrap();
    }
}
