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
    }];
    let live = road_story(&fleet, &[], None).unwrap();
    assert_eq!(live.story.status, Status::Live);
    assert_eq!(live.story.target, Some(Target::Resident(4)));
    let story_id = live.story.id;

    fleet[0].stage = Some(FreightStage::Outbound);
    fleet[0].recovery = None;
    let recovery = event(2, "roadside recovery", freight.clone());
    let moving = road_story(&fleet, &[], Some(&recovery)).unwrap();
    assert_eq!(moving.story.target, Some(Target::Resident(4)));

    let delivery = event(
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
    // The truck and driver have since taken another order.
    fleet[0].order = Some(8);
    let events = [delivery.clone(), recovery];
    let resolved = road_story(&fleet, &events, None).unwrap();
    assert_eq!(resolved.story.id, story_id);
    assert_eq!(resolved.story.status, Status::Resolved);
    assert_eq!(resolved.story.target, Some(Target::Place(9)));
    assert_eq!(resolved.outcome.unwrap().id, delivery.id);

    let late = road_story(&[], &[], Some(&delivery)).unwrap();
    assert_eq!(late.story.target, Some(Target::Place(9)));
    assert_eq!(late.outcome.unwrap().id, delivery.id);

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
