use sim_core::{Event, Payload, Place, Sim, SledgeRefit, VILLAGE};

#[test]
fn workshop_handoff_survives_a_save_between_shifts() {
    let mut sim = Sim::new(42, VILLAGE);
    let (initial, _) = sim.snapshot();
    let piece = initial
        .things
        .iter()
        .find(|r| r.refit == Some(SledgeRefit::Loose))
        .unwrap();
    let serial = piece.serial;
    let Place::Stored(cabinet) = piece.place else {
        panic!("the sledge starts in the cabinet");
    };
    let mut seen = 0;
    let mut trace = Vec::<Event>::new();
    let mut step = |sim: &mut Sim| {
        sim.advance(sim.state().clock.now + 1);
        for e in sim.state().events.iter().skip_while(|e| e.id <= seen) {
            if matches!(e.payload,
                Payload::Object { thing, .. }
                | Payload::Workshop { thing, .. }
                | Payload::SledgeRefit { thing, .. } if thing == serial)
            {
                trace.push(e.clone());
            }
        }
        seen = sim.state().stats.events;
        trace.last().cloned()
    };
    let handoff = loop {
        let event = step(&mut sim);
        if let Some(e) = event.filter(|e| e.kind == "handoff") {
            break e;
        }
        assert!(sim.state().clock.now < 5 * 1440, "no sledge handoff");
    };
    let staged = sim.thing(serial).unwrap();
    assert_eq!(staged.place, Place::Room(handoff.room));
    assert_eq!(staged.left, 0);
    let Some(SledgeRefit::Prepared { by, resume_at }) = staged.refit else {
        panic!("the sledge must be ready for the next worker");
    };
    assert_eq!(by, handoff.actor);
    assert_eq!(resume_at, handoff.time);
    let (open, length) = sim.workday(handoff.actor);
    assert_eq!(handoff.time % 1440, (open + length) % 1440);

    let bytes = serde_json::to_vec(&sim.snapshot()).unwrap();
    let (state, agents) = serde_json::from_slice(&bytes).unwrap();
    let mut restored = Sim::restore(state, agents).unwrap();
    assert_eq!(restored.thing(serial), Some(staged));
    let delivery = loop {
        let event = step(&mut restored);
        if let Some(e) = event.filter(|e| e.kind == "deliver") {
            break e;
        }
        assert!(restored.state().clock.now < 8 * 1440, "no sledge delivery");
    };
    assert_ne!(delivery.actor, handoff.actor);
    let resumed = trace.iter().find(|e| e.kind == "resume").unwrap();
    assert_eq!(resumed.actor, delivery.actor);
    assert_eq!(resumed.peer, Some(handoff.actor));
    assert!(resumed.time >= resume_at);
    let fitting = trace.iter().find(|e| e.kind == "fit").unwrap();
    assert_ne!(fitting.room, handoff.room);
    assert_eq!(fitting.actor, delivery.actor);

    let delivered = restored.thing(serial).unwrap();
    assert_eq!(delivered.place, Place::Stored(cabinet));
    assert_eq!(delivered.item, piece.item);
    assert_eq!(delivered.owner, piece.owner);
    assert_eq!(delivered.refit, None);
    assert_eq!(
        restored
            .snapshot()
            .0
            .things
            .iter()
            .filter(|r| r.item == piece.item)
            .count(),
        initial
            .things
            .iter()
            .filter(|r| r.item == piece.item)
            .count()
    );
    assert!(delivered.left > 0);
    assert_eq!(trace.iter().filter(|e| e.kind == "deliver").count(), 1);

    // The restored world must move exactly the same material and make the
    // same deliveries as the uninterrupted one.
    sim.advance(delivery.time);
    let control = sim.snapshot().0;
    let replay = restored.snapshot().0;
    assert_eq!(control.things, replay.things);
    assert_eq!(control.thing_next, replay.thing_next);
    assert_eq!(
        serde_json::to_value(control.resources).unwrap(),
        serde_json::to_value(replay.resources).unwrap()
    );

    if let Some(path) = std::env::var_os("SLEDGE_EVENT_TRACE") {
        use std::io::Write;
        let mut file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
        for event in trace {
            serde_json::to_writer(&mut file, &event).unwrap();
            writeln!(file).unwrap();
        }
        file.flush().unwrap();
    }
}
