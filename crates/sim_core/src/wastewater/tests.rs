use super::*;

fn paired_afternoon() -> (Sim, Sim, Id, Id) {
    let mut fault = Sim::new(42, VILLAGE);
    fault.suppress_wastewater_faults();
    fault.advance(17 * 60);
    let room = fault.wash_house_room().unwrap();
    let jory = fault
        .s
        .data
        .people
        .iter()
        .find(|p| p.name == "Jory Pask")
        .unwrap()
        .id;
    let work = fault.s.data.people[jory].job;
    let (state, agents) = fault.snapshot();
    let mut control = Sim::restore(state, agents).unwrap();
    for sim in [&mut fault, &mut control] {
        crate::tests::relocate(sim, jory, work);
        sim.start(jory, Wait, work, 5);
        let a = sim.edit(jory);
        (a.hunger, a.fatigue, a.strain, a.cold) = (120, 300, 420, 0);
        sim.s.wash_house = wash_house::WashHouse::default();
        sim.s.wash_house.lit = Some((0, sim.copper_keeper().unwrap()));
        let (state, agents) = sim.snapshot();
        *sim = Sim::restore(state, agents).unwrap();
    }
    fault.s.wastewater = Branch {
        wear: 1 + (draw(42, 8910, 0) % 2) as u8,
        ..Branch::default()
    };
    for sim in [&mut fault, &mut control] {
        sim.wash_discharge();
    }
    (fault, control, room, jory)
}

#[test]
fn wastewater_closes_only_its_room_and_residents_choose_home() {
    let (mut fault, mut control, room, jory) = paired_afternoon();
    let due = fault.s.clock.now + 1;
    assert_eq!(fault.wastewater_deadline(), due);
    let (state, agents) = fault.snapshot();
    let mut resumed = Sim::restore(state, agents).unwrap();
    for sim in [&mut fault, &mut control, &mut resumed] {
        sim.advance(due);
        sim.check();
    }
    assert_eq!(fault.s.wastewater, resumed.s.wastewater);
    assert!(fault.s.events.iter().any(|e| e.kind == "closed"
        && e.time == due
        && matches!(e.payload, Payload::Wastewater { room: closed } if closed == room)));
    for (i, _) in fault.s.data.rooms.iter().enumerate() {
        assert_eq!(fault.wastewater_room_open(i), i != room);
        assert!(control.wastewater_room_open(i));
    }
    assert_eq!(fault.s.power, control.s.power);
    assert_eq!(fault.s.wash_house, control.s.wash_house);
    assert!(control.bath_offer(jory).is_some());
    assert!(fault.bath_offer(jory).is_none());
    assert_eq!(control.choose(jory).0.to, room);
    let alternative = fault.choose(jory).0;
    assert_eq!(
        (alternative.act, alternative.to),
        (Rest, fault.s.data.people[jory].home)
    );
    let from = fault.get(jory).room;
    assert!(matches!(fault.access(jory, from, room, Some(Rest)),
        Err(Blocked::WastewaterClosed { room: closed }) if closed == room));
}

#[test]
fn wastewater_stays_closed_without_a_part_and_reopens_after_work_and_drainage() {
    let (mut repaired, _, room, _) = paired_afternoon();
    let (mut state, agents) = repaired.snapshot();
    let item = state.data.item_id(PART).unwrap();
    state.things.retain(|t| t.item != Some(item));
    let mut missing = Sim::restore(state, agents).unwrap();
    let shop = crate::tests::room(&repaired.s.data, "kitt-boatshed");
    let fitter = repaired
        .s
        .data
        .active_residents()
        .find(|p| p.job == shop)
        .unwrap()
        .id;
    let due = repaired.s.clock.now + 1;
    for sim in [&mut repaired, &mut missing] {
        crate::tests::relocate(sim, fitter, shop);
        sim.start(fitter, Wait, shop, 1);
        let (state, agents) = sim.snapshot();
        *sim = Sim::restore(state, agents).unwrap();
        sim.advance(due);
        assert!(!sim.wastewater_room_open(room));
    }
    assert!(matches!(
        repaired.s.wastewater.phase,
        Phase::Carrying { .. }
    ));
    assert_eq!(missing.s.wastewater.phase, Phase::Blocked);
    while !matches!(repaired.s.wastewater.phase, Phase::Clearing { .. }) {
        assert!(
            repaired.s.clock.now < due + 45,
            "The fitter did not reach the hatch"
        );
        repaired.advance(repaired.s.clock.now + 1);
    }
    let work_end = repaired.get(fitter).end;
    repaired.advance(work_end - 1);
    assert!(!repaired.wastewater_room_open(room));
    repaired.advance(work_end);
    assert_eq!(repaired.s.wastewater.phase, Phase::Draining { fitter });
    let opens = repaired.wastewater_deadline();
    repaired.advance(opens - 1);
    assert!(!repaired.wastewater_room_open(room));
    repaired.advance(opens);
    missing.advance(opens);
    assert!(repaired.wastewater_room_open(room));
    assert!(!missing.wastewater_room_open(room));
    assert!(repaired.s.events.iter().any(|e| e.system == "wastewater"
        && e.kind == "reopened"
        && e.actor == fitter
        && e.time == opens));
    assert_eq!(repaired.s.power, missing.s.power);
    repaired.check();
    missing.check();
}

#[test]
fn wastewater_defaults_when_loading_a_save_without_the_field() {
    let (state, agents) = Sim::new(42, VILLAGE).snapshot();
    let mut old = serde_json::to_value(state).unwrap();
    old.as_object_mut().unwrap().remove("wastewater").unwrap();
    let sim = Sim::restore(serde_json::from_value(old).unwrap(), agents).unwrap();
    assert_eq!(sim.s.wastewater, Branch::default());
    assert!(sim.wastewater_room_open(sim.wash_house_room().unwrap()));
}

#[test]
fn wastewater_storm_backup_requires_a_severe_gale_and_a_busy_branch() {
    let (seed, gale) = (0..1000)
        .filter(|&seed| draw(seed, 8910, 0) % 2 == 1)
        .filter_map(|seed| storms::spell_in(seed, 0).map(|gale| (seed, gale)))
        .find(|(_, gale)| gale.kind == storms::SpellKind::Gale && gale.severity == 3)
        .unwrap();
    let mut storm = Sim::new(seed, VILLAGE);
    let mut calm = Sim::new(seed, VILLAGE);
    storm.s.clock.now = gale.starts;
    calm.s.clock.now = gale.ends;
    for sim in [&mut storm, &mut calm] {
        sim.wash_discharge();
        assert_eq!(sim.s.wastewater.phase, Phase::Ready);
        sim.wash_discharge();
    }
    assert_eq!(calm.s.wastewater.phase, Phase::Ready);
    assert_eq!(
        storm.s.wastewater.phase,
        Phase::Due {
            at: gale.starts + 1,
            storm: true
        }
    );
}
