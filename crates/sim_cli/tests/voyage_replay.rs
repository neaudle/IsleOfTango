use sim_core::{Act, Payload, Portal, Sim, VILLAGE};

#[test]
fn offshore_work_voyage_survives_json_save_and_commits_once() {
    let mut live = Sim::new(42, VILLAGE);
    let mut trip = None;
    for minute in 1..=30 * 1440 {
        live.advance(minute);
        trip = (0..VILLAGE).find(|&i| {
            let a = live.get(i);
            a.act == Act::Travel
                && a.start < minute
                && minute < a.end
                && matches!(live.state().data.rooms[a.target].portal, Portal::Sea)
                && a.plan
                    .as_ref()
                    .is_some_and(|p| p.act == Act::Work && p.to == a.target)
        });
        if trip.is_some() {
            break;
        }
    }
    let actor = trip.expect("seed 42 must produce an offshore work voyage");
    let a = live.get(actor);
    let sea = a.target;
    let arrival = a.end;
    let before = live.state().stats.events;
    eprintln!(
        "actor {actor}, saved minute {}, arrival {arrival}, sea {sea}",
        live.state().clock.now
    );
    let bytes = serde_json::to_vec(&live.save_view()).unwrap();
    let (state, agents) = serde_json::from_slice(&bytes).unwrap();
    let mut restored = Sim::restore(state, agents).unwrap();
    assert_eq!(live.inbound(), restored.inbound());
    assert!(live.inbound()[sea] > 0);
    assert_eq!(live.state().clock.queue, restored.state().clock.queue);
    assert_eq!(bytes, serde_json::to_vec(&restored.save_view()).unwrap());
    live.advance(arrival);
    restored.advance(arrival);
    assert_eq!(live.get(actor).room, sea);
    assert_eq!(live.get(actor).act, Act::Work);
    assert_eq!(
        live.state()
            .events
            .iter()
            .filter(|e| e.id > before
                && e.actor == actor
                && e.room == sea
                && matches!(
                    e.payload,
                    Payload::Activity {
                        act: Act::Travel,
                        ..
                    }
                ))
            .count(),
        1
    );
    assert_eq!(live.inbound(), restored.inbound());
    assert_eq!(
        serde_json::to_vec(&live.save_view()).unwrap(),
        serde_json::to_vec(&restored.save_view()).unwrap()
    );
    let end = live.get(actor).end;
    live.advance(end);
    restored.advance(end);
    let harvest: Vec<_> = live
        .state()
        .events
        .iter()
        .filter(|e| {
            e.id > before
                && e.actor == actor
                && e.room == sea
                && matches!(e.payload, Payload::Harvest { .. })
        })
        .collect();
    assert_eq!(
        harvest.len(),
        1,
        "one work shift must harvest exactly once: {harvest:?}"
    );
    assert_eq!(live.inbound(), restored.inbound());
    assert_eq!(
        serde_json::to_vec(&live.save_view()).unwrap(),
        serde_json::to_vec(&restored.save_view()).unwrap()
    );
    live.check();
    restored.check();
}
