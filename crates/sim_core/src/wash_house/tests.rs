use super::*;

fn person(sim: &Sim, name: &str) -> Id {
    sim.s
        .data
        .people
        .iter()
        .position(|p| p.name == name)
        .unwrap()
}

fn aching(sim: &mut Sim, i: Id, room: Id) {
    crate::tests::relocate(sim, i, room);
    let a = sim.edit(i);
    (a.hunger, a.fatigue, a.strain, a.cold) = (120, 300, 420, 0);
}

/// Day 0 at 16:40: Wynn, the hall keeper, is in the wash house to light the
/// copper in one run and nowhere near it in the other. At 17:00 Jory comes off
/// the smokehouse with a shift's ache in his shoulders.
fn afternoon(lit: bool) -> (Sim, Id, Id, Id) {
    let mut sim = Sim::new(42, VILLAGE);
    let wash = sim.wash_house_room().unwrap();
    let smokehouse = crate::tests::room(&sim.s.data, "kitt-smokehouse");
    let wynn = person(&sim, "Wynn Quill");
    let jory = person(&sim, "Jory Pask");
    sim.advance(16 * 60 + 40);
    // Wynn keeps the copper on her own each afternoon; start both runs from
    // a copper not yet lit and an empty wash house.
    assert!(
        sim.s.wash_house.lit.is_some_and(|(_, who)| who == wynn),
        "Wynn should have lit the copper on her own by now"
    );
    sim.s.wash_house = WashHouse::default();
    let inside: Vec<Id> = sim.present[wash].iter().copied().collect();
    for j in inside {
        let home = sim.s.data.people[j].home;
        crate::tests::relocate(&mut sim, j, home);
    }
    if lit {
        crate::tests::relocate(&mut sim, wynn, wash);
        assert_eq!(sim.copper_keeper(), Some(wynn));
        let w = sim.edit(wynn);
        (w.hunger, w.fatigue) = (100, 200);
        let offered = sim.stoke_offer(wynn);
        assert_eq!(
            offered,
            Some(wash),
            "the keeper should be offered the copper"
        );
        let (plan, ..) = sim.choose(wynn);
        assert_eq!(plan.to, wash);
        assert_eq!(plan.why.as_ref().unwrap().provider, STOKE);
        sim.run_plan(wynn, plan);
    } else {
        // The keeper took the ferry to the bay for the afternoon.
        let pier = crate::tests::room(&sim.s.data, "bay-isle-pier");
        crate::tests::relocate(&mut sim, wynn, pier);
    }
    sim.advance(17 * 60);
    // Anyone who set out for a soak before the reset found the copper cold;
    // that is the day's business, not this test's.
    sim.s.wash_house.bathed.clear();
    sim.s.wash_house.waited.clear();
    aching(&mut sim, jory, smokehouse);
    (sim, wash, wynn, jory)
}

#[test]
fn a_hot_copper_sends_jory_to_the_wash_house_and_a_cold_one_sends_him_home() {
    let (mut hot, wash, wynn, jory) = afternoon(true);
    assert!(hot.copper_hot());
    assert!(hot.s.events.iter().any(|e| e.actor == wynn
        && e.room == wash
        && e.kind == "copper lit"
        && matches!(e.payload, Payload::WashHouse { .. })));
    let view = hot.wash_house_view().unwrap();
    assert!(view.hot && view.lit_by == Some(wynn));

    assert!(
        hot.bath_offer(jory).is_some(),
        "{:?} {:?}",
        hot.s.wash_house,
        hot.wash_house_view()
    );
    let (plan, ..) = hot.choose(jory);
    assert_eq!(plan.act, Rest);
    assert_eq!(plan.to, wash, "{:?}", plan.why);
    assert_eq!(plan.why.as_ref().unwrap().provider, BATH);
    hot.run_plan(jory, plan);
    let mut soaked = None;
    for t in hot.s.clock.now + 1..hot.s.clock.now + 120 {
        hot.advance(t);
        soaked = hot
            .s
            .events
            .iter()
            .find(|e| e.actor == jory && e.kind == "soaked")
            .cloned();
        if soaked.is_some() {
            break;
        }
    }
    let soaked = soaked.expect("Jory never finished a soak");
    assert_eq!(soaked.room, wash);
    assert!(soaked.detail.contains("Jory"), "{}", soaked.detail);
    // Once a day: the tub is not offered again.
    assert_eq!(hot.bath_offer(jory), None);

    let (mut cold, wash, _, jory) = afternoon(false);
    assert!(!cold.copper_hot());
    assert_eq!(cold.bath_offer(jory), None);
    let (plan, ..) = cold.choose(jory);
    assert_ne!(plan.to, wash, "{:?}", plan.why);
    // One already on the way finds it cold and turns for home.
    let mut walk = plan;
    walk.act = Rest;
    walk.to = wash;
    walk.why.as_mut().unwrap().provider = BATH.into();
    cold.run_plan(jory, walk);
    for t in cold.s.clock.now + 1..cold.s.clock.now + 60 {
        cold.advance(t);
        if cold.s.events.iter().any(|e| e.kind == "cold copper") {
            break;
        }
    }
    let turned = cold
        .s
        .events
        .iter()
        .find(|e| e.actor == jory && e.kind == "cold copper")
        .expect("Jory never found the copper cold");
    assert_eq!(turned.room, wash);
    assert_eq!(cold.bath_offer(jory), None);
}

#[test]
fn a_third_bather_waits_once_on_the_bench() {
    let (mut sim, wash, _, jory) = afternoon(true);
    let others: Vec<Id> = ["Cato Pask", "Ingrid Fell"]
        .iter()
        .map(|k| person(&sim, k))
        .collect();
    for &j in &others {
        aching(&mut sim, j, wash);
        let plan = sim.choose(j).0;
        assert_eq!(plan.to, wash);
        sim.run_plan(j, plan);
    }
    assert_eq!(sim.wash_house_view().unwrap().tubs, TUBS);
    assert_eq!(
        sim.bath_offer(jory),
        None,
        "a full house is not worth the walk"
    );
    crate::tests::relocate(&mut sim, jory, wash);
    assert!(sim.bath_offer(jory).is_some(), "one at the door may wait");
    let plan = sim.choose(jory).0;
    assert_eq!(plan.why.as_ref().unwrap().provider, BATH);
    sim.run_plan(jory, plan);
    assert_eq!(sim.get(jory).act, Wait);
    assert!(
        sim.s
            .events
            .iter()
            .any(|e| e.actor == jory && e.kind == "waited")
    );
    assert_eq!(sim.wash_house_view().unwrap().waiting, 1);
}

#[test]
fn an_empty_tank_changes_jorys_plan_until_wynn_delivers_water() {
    let (mut supplied, wash, wynn, jory) = afternoon(true);
    let (state, agents) = supplied.snapshot();
    let mut dry = Sim::restore(state, agents).unwrap();

    let bath = supplied.choose(jory).0;
    assert_eq!(bath.to, wash);
    assert_eq!(bath.why.unwrap().provider, BATH);
    let stock = supplied.s.wash_house.water.tank;
    aching(&mut supplied, jory, wash);
    let bath = supplied.choose(jory).0;
    supplied.run_plan(jory, bath);
    assert_eq!(supplied.s.wash_house.water.tank, stock - 1);

    dry.s.wash_house.water.tank = 0;
    let (state, agents) = dry.snapshot();
    let mut dry = Sim::restore(state, agents).unwrap();
    assert!(dry.wash_house_view().unwrap().water.unwrap().needs_water);
    assert!(dry.copper_hot());
    assert_ne!(dry.choose(jory).0.to, wash);

    let hall = crate::tests::room(&dry.s.data, "kitt-hall");
    crate::tests::relocate(&mut dry, wynn, hall);
    let keeper = dry.edit(wynn);
    (keeper.hunger, keeper.fatigue) = (50, 100);
    let fetch = dry.choose(wynn).0;
    assert_eq!(fetch.to, hall);
    assert_eq!(fetch.why.as_ref().unwrap().provider, water::FETCH);
    dry.run_plan(wynn, fetch);
    dry.advance(dry.get(wynn).end);
    let carrying = dry.wash_house_view().unwrap().water.unwrap();
    assert!(carrying.carrying && carrying.needs_water && !carrying.reserve_available);
    assert!(dry.bath_offer(jory).is_none());

    let (state, agents) = dry.snapshot();
    let mut dry = Sim::restore(state, agents).unwrap();
    let deadline = dry.s.clock.now + 90;
    while dry.s.wash_house.water.tank == 0 && dry.s.clock.now < deadline {
        dry.advance(dry.s.clock.now + 1);
    }
    let restored = dry.wash_house_view().unwrap().water.unwrap();
    assert!(!restored.needs_water && !restored.carrying);
    assert!(restored.delivered_at.is_some());
    assert!(dry.s.events.iter().any(|event| {
        event.actor == wynn && event.room == wash && event.kind == "tank replenished"
    }));

    let smokehouse = crate::tests::room(&dry.s.data, "kitt-smokehouse");
    aching(&mut dry, jory, smokehouse);
    assert_eq!(dry.choose(jory).0.why.unwrap().provider, BATH);
}
