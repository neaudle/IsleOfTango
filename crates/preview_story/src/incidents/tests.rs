use super::*;
use sim_core::{
    Event, FreightStage, FreightTruck, MissedFreight, Outcome, Payload, Supply, Vehicle,
};

#[test]
fn freight_incident_targets() {
    let event = |id, kind: &str, payload| Event {
        id,
        time: id,
        actor: 4,
        peer: None,
        room: 2,
        parents: vec![],
        links: Vec::new(),
        system: "freight".into(),
        kind: kind.into(),
        outcome: Outcome::Fine,
        detail: String::new(),
        payload,
    };
    let freight = Payload::Freight { order: 7, to: 9 };
    let mut fleet = [FreightTruck {
        vehicle: Vehicle::Truck,
        depot: 2,
        pier: 3,
        market: 9,
        driver: Some(4),
        order: Some(7),
        stage: Some(FreightStage::Stalled),
        units: 12,
        then: None,
        recovery: Some(
            serde_json::from_value(serde_json::json!({
                "driver": 4, "depot": 2, "stop": 3, "fraction": 0.5,
                "responder": null, "walking": 0, "arrived": false, "returning": false,
                "elapsed": 1, "remaining": 1, "event": 1
            }))
            .unwrap(),
        ),
        cargo: "bags of salt",
    }];
    let breakdown = event(1, "breakdown", freight.clone());
    let mut history = std::collections::VecDeque::from([breakdown]);
    let beats = RoadBeats::read(&fleet, &history, None);
    let live = road_story(&fleet, &beats).unwrap();
    assert_eq!(live.story.status, Status::Live);
    assert_eq!(live.story.target, Some(Target::Resident(4)));
    let story_id = live.story.id;

    fleet[0].stage = Some(FreightStage::Outbound);
    fleet[0].recovery = None;
    let mut recovery = event(2, "roadside recovery", freight.clone());
    recovery.parents = vec![1];
    history.push_back(recovery.clone());
    let beats = RoadBeats::read(&fleet, &history, Some(&recovery));
    let moving = road_story(&fleet, &beats).unwrap();
    assert_eq!(moving.story.status, Status::Waiting);
    assert_eq!(moving.story.target, Some(Target::Resident(4)));
    let unconfirmed = road_story(&[], &beats).unwrap();
    assert_eq!(unconfirmed.story.target, None);

    let mut delivery = event(
        3,
        "deliver",
        Payload::Supply {
            order: 7,
            part: 1,
            from: 2,
            to: 9,
            stage: Supply::Delivered,
        },
    );
    delivery.parents = vec![2];
    history.push_back(delivery.clone());
    for id in 4..500 {
        history.push_back(event(id, "ordinary activity", Payload::Failure));
    }
    assert!(history.iter().rev().take(384).all(|event| event.id > 3));

    // The truck and driver have since taken another order. News opens only
    // now, with every turning point outside the ordinary frame tail.
    fleet[0].order = Some(8);
    let beats = RoadBeats::read(&fleet, &history, Some(&delivery));
    assert_eq!(
        beats
            .events()
            .iter()
            .map(|event| event.id)
            .collect::<Vec<_>>(),
        [1, 2, 3]
    );
    assert!(beats.owns(&delivery));
    let resolved = road_story(&fleet, &beats).unwrap();
    assert_eq!(resolved.story.id, story_id);
    assert_eq!(resolved.story.status, Status::Resolved);
    assert_eq!(resolved.story.target, Some(Target::Place(9)));
    assert_eq!(resolved.outcome.unwrap().id, delivery.id);

    history.drain(..3);
    let beats = RoadBeats::read(&[], &history, Some(&delivery));
    let late = road_story(&[], &beats).unwrap();
    assert_eq!(late.story.target, Some(Target::Place(9)));
    assert_eq!(
        beats.events().len(),
        1,
        "only the authoritative pin remains"
    );

    let mut miss = MissedFreight {
        order: 8,
        retry_at: 2,
        delay: event(1, "delayed", Payload::Freight { order: 8, to: 9 }),
        shift: None,
        pickup: None,
        delivery: None,
        serving: None,
        supper: None,
    };
    let salt = salt_story(&miss, &fleet, |_| None).unwrap();
    assert_eq!(salt.story.status, Status::Live);
    assert_eq!(salt.story.target, Some(Target::Resident(4)));
    miss.delivery = Some(event(
        4,
        "deliver",
        Payload::Supply {
            order: 8,
            part: 1,
            from: 2,
            to: 9,
            stage: Supply::Delivered,
        },
    ));
    let restocked = salt_story(&miss, &fleet, |_| None).unwrap();
    assert_eq!(restocked.story.id, salt.story.id);
    assert_eq!(restocked.story.status, Status::Resolved);
    assert_eq!(restocked.story.target, Some(Target::Place(9)));
}

/// The seeded Relay Yard fault, run by the kernel: News follows the same
/// typed links the Log traces, keeps history apart from the live grid, and
/// tells the same story after a save and restore.
#[test]
fn feeder_outage_story_follows_typed_links_and_survives_restore() {
    use sim_core::{Lookup, Sim, power};
    let mut sim = Sim::reach_repair_scene(42, true);
    let fault = sim.state().clock.now + 1;
    sim.advance(fault + 11);
    let events: Vec<Event> = sim.state().events.iter().cloned().collect();
    let grid = &sim.state().power;
    let worker = (0..sim.state().data.people.len()).find(|&i| grid.repair_activity(i).is_some());
    let live = power_story(
        &events,
        grid.room_powered(power::WORKSHOP),
        worker,
        sim.state().clock.now,
    )
    .expect("the seeded fault is a story");
    assert!(!live.powered_now, "the Workshop is dark during the repair");
    assert_eq!(live.outage().kind, "outage");
    assert_eq!(live.story.status, Status::Live);
    assert_eq!(live.story.target, worker.map(Target::Resident));
    let outage = live.story.id;

    let (state, agents) = sim.snapshot();
    let mut resumed = Sim::restore(state, agents).unwrap();
    sim.advance(power::REPAIR_SCENE_MINUTE);
    resumed.advance(power::REPAIR_SCENE_MINUTE);
    let tell = |sim: &Sim| {
        let events: Vec<Event> = sim.state().events.iter().cloned().collect();
        let grid = &sim.state().power;
        let s = power_story(
            &events,
            grid.room_powered(power::WORKSHOP),
            None,
            sim.state().clock.now,
        )
        .unwrap();
        let steps: Vec<(u64, String)> = s.steps.iter().map(|e| (e.id, e.kind.clone())).collect();
        let shifts: Vec<u64> = s.shifts.iter().map(|e| e.id).collect();
        (
            s.story.id,
            s.story.status,
            s.story.target,
            steps,
            shifts,
            s.workshop,
        )
    };
    let (id, status, target, steps, shifts, workshop) = tell(&sim);
    assert_eq!(tell(&resumed), tell(&sim), "the story survives restore");
    assert_eq!(id, outage, "the same outage, not a later guess");
    assert_eq!(status, Status::Resolved);
    assert_eq!(target, Some(Target::Place(workshop)));
    let kinds: Vec<&str> = steps.iter().map(|(_, k)| k.as_str()).collect();
    assert!(
        kinds.starts_with(&[
            "outage",
            "diagnosed",
            "part collected",
            "part installed",
            "restored"
        ]),
        "{kinds:?}"
    );
    assert!(!shifts.is_empty(), "the outage moved a shift");
    // News and the Log agree: the Log's trace back from the last stage and
    // from every moved shift reaches this outage.
    let last = steps.last().unwrap().0;
    let (chain, _) = Lookup::chain(&sim, last);
    for (stage, _) in &steps {
        assert!(
            chain.contains(stage),
            "the Log trace includes stage #{stage}"
        );
    }
    for shift in &shifts {
        assert!(Lookup::chain(&sim, *shift).0.contains(&outage));
    }
    // Two days after the last stage, the finished story leaves the front page.
    let gone = sim.state().clock.now + RESOLVED_FOR + 1;
    let events: Vec<Event> = sim.state().events.iter().cloned().collect();
    assert!(power_story(&events, true, None, gone).is_none());
}
