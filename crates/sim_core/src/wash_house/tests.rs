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
    // Both copper cases need a working outflow. Wastewater tests cover
    // closures separately, including residents being sent home.
    sim.suppress_wastewater_faults();
    assert!(sim.wastewater_room_open(wash));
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

fn checkpoint_trace(sim: &Sim, actor: Id, site: Id, after: u64) -> String {
    use std::fmt::Write;

    let resident = sim.get(actor);
    let room = |id: Id| {
        sim.s
            .data
            .rooms
            .get(id)
            .map_or("<unknown>", |r| r.name.as_str())
    };
    let mut trace = format!(
        "seed {} actor {} ({actor}) minute {} activity {:?} since {} at {} ({}) toward {} ({})\nexpected site {} ({site}), checkpoint starts after event #{after}",
        sim.s.seed,
        sim.s.data.people[actor].name,
        sim.s.clock.now,
        resident.act,
        resident.start,
        room(resident.room),
        resident.room,
        room(resident.target),
        resident.target,
        room(site),
    );
    let recent: Vec<_> = sim
        .s
        .events
        .iter()
        .rev()
        .filter(|e| e.actor == actor && e.system == "wash house")
        .take(8)
        .collect();
    if recent.is_empty() {
        trace.push_str("\nno retained wash-house events for this resident");
    }
    for event in recent.into_iter().rev() {
        let phase = if event.id <= after {
            "before checkpoint"
        } else {
            "during checkpoint"
        };
        write!(
            trace,
            "\n#{}, minute {} [{phase}] {} at {} ({}): {}",
            event.id,
            event.time,
            event.kind,
            room(event.room),
            event.room,
            event.detail
        )
        .unwrap();
    }
    trace
}

fn checkpoint_event<'a>(
    sim: &'a Sim,
    actor: Id,
    site: Id,
    after: u64,
    kind: &str,
) -> Result<&'a Event, String> {
    sim.s
        .events
        .iter()
        .rev()
        .take_while(|e| e.id > after)
        .find(|e| e.actor == actor && e.room == site && e.system == "wash house" && e.kind == kind)
        .ok_or_else(|| {
            format!(
                "missed {kind} checkpoint\n{}",
                checkpoint_trace(sim, actor, site, after)
            )
        })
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

    // Hygiene alone can qualify both an off-shift resident and the keeper.
    let room = hot.get(jory).room;
    for actor in [jory, wynn] {
        hot.s.wash_house.personal_odour.remove(&actor);
        let a = hot.edit(actor);
        (a.strain, a.cold) = (0, 0);
        assert!(!hot.wants_soak(actor));
        hot.s.wash_house.personal_odour.insert(actor, 35);
        assert!(hot.wants_soak(actor));
    }
    hot.s.wash_house.personal_odour.remove(&wynn);
    aching(&mut hot, jory, room);

    let after = hot.s.stats.events;
    assert!(
        hot.bath_offer(jory).is_some(),
        "Jory should be offered a bath: {:?}\n{}",
        hot.s.wash_house,
        checkpoint_trace(&hot, jory, wash, after)
    );
    let (plan, ..) = hot.choose(jory);
    assert_eq!(plan.act, Rest);
    assert_eq!(plan.to, wash, "{:?}", plan.why);
    assert_eq!(plan.why.as_ref().unwrap().provider, BATH);
    let deadline = hot.s.clock.now + 119;
    hot.run_plan(jory, plan);
    while !hot.soaking(wash).any(|actor| actor == jory) && hot.s.clock.now < deadline {
        hot.advance(hot.s.clock.now + 1);
    }
    if hot.soaking(wash).any(|actor| actor == jory) {
        hot.advance(hot.get(jory).end.min(deadline));
    }
    let soaked = checkpoint_event(&hot, jory, wash, after, "soaked")
        .unwrap_or_else(|report| panic!("{report}"));
    assert!(soaked.detail.contains("Jory"), "{}", soaked.detail);
    assert!(!hot.s.wash_house.personal_odour.contains_key(&jory));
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
    let after = cold.s.stats.events;
    let deadline = cold.s.clock.now + 59;
    cold.run_plan(jory, walk);
    while !cold.s.wash_house.bathed.contains(&jory) && cold.s.clock.now < deadline {
        cold.advance(cold.s.clock.now + 1);
    }
    checkpoint_event(&cold, jory, wash, after, "cold copper")
        .unwrap_or_else(|report| panic!("{report}"));
    assert_eq!(cold.bath_offer(jory), None);
}

#[test]
fn missed_wash_checkpoint_reports_old_absent_and_wrong_site_events() {
    let mut sim = Sim::new(42, VILLAGE);
    let wash = sim.wash_house_room().unwrap();
    let jory = person(&sim, "Jory Pask");
    let home = sim.s.data.people[jory].home;
    crate::tests::relocate(&mut sim, jory, wash);
    let record_soak = |sim: &mut Sim| {
        sim.log(
            jory,
            "wash house",
            "soaked",
            None,
            String::new(),
            Payload::WashHouse { tubs: 1 },
            vec![],
        )
    };

    let absent = checkpoint_event(&sim, jory, wash, sim.s.stats.events, "soaked").unwrap_err();
    assert!(absent.contains("seed 42 actor Jory Pask"));
    assert!(absent.contains("minute 0 activity Rest"));
    assert!(absent.contains("no retained wash-house events"));

    let after = record_soak(&mut sim);
    let old = checkpoint_event(&sim, jory, wash, after, "soaked").unwrap_err();
    assert!(old.contains(&format!(
        "[before checkpoint] soaked at {}",
        sim.s.data.rooms[wash].name
    )));

    crate::tests::relocate(&mut sim, jory, home);
    record_soak(&mut sim);
    let wrong = checkpoint_event(&sim, jory, wash, after, "soaked").unwrap_err();
    assert!(wrong.contains(&format!(
        "[during checkpoint] soaked at {}",
        sim.s.data.rooms[home].name
    )));

    crate::tests::relocate(&mut sim, jory, wash);
    let fresh = record_soak(&mut sim);
    assert_eq!(
        checkpoint_event(&sim, jory, wash, after, "soaked")
            .unwrap()
            .id,
        fresh
    );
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
