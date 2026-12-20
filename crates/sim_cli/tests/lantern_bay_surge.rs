use serde_json::json;
use sim_core::{ApronStatus, Payload, Place, Sim, VILLAGE};
use std::path::Path;
use std::{collections::BTreeSet, io::Write};

const SEED: u64 = 988;
const WARNING: u64 = 639;
const SURGE: u64 = 2079;
const EBB: u64 = 3159;

#[test]
fn lantern_bay_surge_cargo_is_conserved_with_and_without_the_crew() {
    let trace_path = std::env::var_os("ISLE_SURGE_TRACE");
    let mut trace = Vec::new();
    let mut frames = Vec::new();
    for delayed in [false, true] {
        let (state, mut agents) = Sim::initial_state(SEED, VILLAGE);
        let room = |key| state.data.rooms.iter().position(|r| r.key == key).unwrap();
        let [apron, yard, ferry] = ["bay-working-apron", "bay-pier-walk", "bay-ferry"].map(room);
        let crate_kind = state
            .data
            .thing_kinds
            .iter()
            .position(|k| k.key == "dock-crate")
            .unwrap();
        let serials: BTreeSet<_> = state
            .things
            .iter()
            .filter(|r| r.kind == crate_kind)
            .map(|r| r.serial)
            .collect();
        assert_eq!(serials.len(), 3);
        if delayed {
            for (p, a) in state.data.people.iter().zip(&mut agents) {
                if p.job == ferry {
                    a.ill_until = EBB + 360;
                }
            }
        }
        let mut sim = Sim::restore(state, agents).unwrap();
        assert_eq!(
            sim.things_at(Place::Room(apron))
                .into_iter()
                .collect::<BTreeSet<_>>(),
            serials
        );

        let mut last = 0;
        let mut warning_count = 0;
        let mut lifted = BTreeSet::new();
        let mut recovered = BTreeSet::new();
        let mut reopened = None;
        let mut inspection = None;
        for minute in 1..=EBB + 1440 {
            sim.advance(minute);
            if trace_path.is_some() && matches!(minute, 630 | 655 | 2130 | 3330 | 3560) {
                let rooms: Vec<_> = [apron, ferry, yard]
                    .iter()
                    .map(|&room| {
                        let r = &sim.state().data.rooms[room];
                        json!({"id": room, "name": r.name, "x": r.x, "y": r.y,
                        "width": r.width, "depth": r.depth})
                    })
                    .collect();
                let cargo: Vec<_> = serials
                    .iter()
                    .map(|&serial| {
                        let r = sim.thing(serial).unwrap();
                        let carrier = match r.place {
                            Place::Carried(who) => {
                                let a = sim.get(who);
                                Some(json!({"name": sim.state().data.people[who].name,
                                "room": a.room, "target": a.target}))
                            }
                            _ => None,
                        };
                        json!({"serial": serial, "name": r.name, "place": r.place,
                        "wet": sim.cargo_is_wet(serial), "carrier": carrier})
                    })
                    .collect();
                frames.push(json!({"seed": SEED, "minute": minute, "delayed": delayed,
                    "status": sim.bay_apron_status(), "rooms": rooms, "cargo": cargo}));
            }
            for event in sim
                .state()
                .events
                .iter()
                .rev()
                .take_while(|e| e.id > last)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
            {
                match event.payload {
                    Payload::Surge { cargo, .. } => match event.kind.as_str() {
                        "surge_warning" => {
                            warning_count += 1;
                            assert_eq!(event.time, WARNING);
                        }
                        "apron_flooded" => assert_eq!(event.time, SURGE),
                        "apron_inspection" => inspection = Some((event.actor, event.time)),
                        "apron_reopened" => reopened = Some(event.time),
                        "cargo_recovered" => {
                            recovered.insert(cargo.unwrap());
                        }
                        _ => {}
                    },
                    Payload::Object {
                        thing,
                        from: Place::Room(room),
                        to: Place::Carried(_),
                        ..
                    } if room == apron && serials.contains(&thing) => {
                        assert!(event.time < SURGE);
                        lifted.insert(thing);
                    }
                    Payload::Object { thing, .. } if serials.contains(&thing) => {}
                    _ => continue,
                }
                let mut record = serde_json::to_value(event).unwrap();
                record["run"] = json!(if delayed { "delayed" } else { "staffed" });
                record["seed"] = json!(SEED);
                record["resident"] = json!(sim.state().data.people[event.actor].name);
                trace.push(record);
            }
            last = sim.state().stats.events;
            if minute == SURGE {
                assert_eq!(sim.bay_apron_status(), ApronStatus::Flooded);
                for &serial in &serials {
                    assert_eq!(sim.cargo_is_wet(serial), delayed);
                    assert_eq!(
                        sim.thing(serial).unwrap().place,
                        Place::Room(if delayed { apron } else { yard })
                    );
                }
                let saved = serde_json::to_vec(&sim.snapshot()).unwrap();
                let (state, agents) = serde_json::from_slice(&saved).unwrap();
                sim = Sim::restore(state, agents).unwrap();
                assert_eq!(sim.bay_gangway_closed(), delayed);
                assert_eq!(sim.surge_incidents().count(), 1);
            }
            if let Some((worker, start)) = inspection.filter(|&(_, start)| minute == start) {
                assert!(start >= EBB);
                assert_eq!(sim.get(worker).room, apron);
                if delayed {
                    for &serial in &serials {
                        assert!(!sim.pick_up(worker, serial));
                    }
                }
                let (state, agents) = sim.snapshot();
                sim = Sim::restore(state, agents).unwrap();
            }
            if minute == EBB {
                assert_eq!(sim.bay_apron_status(), ApronStatus::AwaitingInspection);
                assert_eq!(
                    serials.iter().filter(|&&t| sim.cargo_is_wet(t)).count(),
                    if delayed { 3 } else { 0 }
                );
            }
        }
        assert_eq!(warning_count, 1);
        assert_eq!(reopened.unwrap(), inspection.unwrap().1 + 15);
        assert_eq!(sim.bay_apron_status(), ApronStatus::Open);
        if delayed {
            assert!(lifted.is_empty());
            assert_eq!(recovered, serials);
        } else {
            assert_eq!(lifted, serials);
            assert!(recovered.is_empty());
        }
        let final_cargo: BTreeSet<_> = sim
            .things()
            .iter()
            .filter(|r| {
                serials.contains(&r.serial)
                    || sim.state().data.thing_kinds[r.kind].key == "dock-crate"
            })
            .map(|r| {
                assert_eq!(r.place, Place::Room(apron));
                assert!(!sim.cargo_is_wet(r.serial));
                r.serial
            })
            .collect();
        assert_eq!(final_cargo, serials);

        // Simulate the rolling log aging out this story before reopening it.
        let (mut state, agents) = sim.snapshot();
        state
            .events
            .retain(|e| !matches!(e.payload, Payload::Surge { .. }));
        let sim = Sim::restore(state, agents).unwrap();
        let data = &sim.state().data;
        let incidents: Vec<_> = sim.surge_incidents().collect();
        assert_eq!(incidents.len(), 1);
        let incident = incidents[0];
        assert_eq!((incident.apron, incident.yard), (apron, yard));
        assert_eq!(incident.starts, SURGE);
        assert_eq!(incident.warning().unwrap().time, WARNING);
        assert_eq!(incident.flooded().unwrap().time, SURGE);
        assert_eq!(sim.surge_incident(incident.id), Some(incident));
        let cargo = |steps: Vec<&sim_core::SurgeStep>| -> BTreeSet<u32> {
            steps.iter().map(|s| s.cargo.as_ref().unwrap().0).collect()
        };
        let secured: Vec<_> = incident.secured().collect();
        let returned: Vec<_> = incident.returned().collect();
        if delayed {
            assert!(secured.is_empty());
            assert_eq!(cargo(incident.wet().collect()), serials);
            assert_eq!(cargo(incident.recovered().collect()), serials);
            for step in incident.wet().chain(incident.recovered()) {
                let crate_name = &step.cargo.as_ref().unwrap().1;
                assert!(step.detail.contains(crate_name.as_str()));
                assert!(incident.matches(data, crate_name));
            }
        } else {
            assert_eq!(cargo(secured.clone()), serials);
            assert_eq!(cargo(returned.clone()), serials);
            assert_eq!(incident.wet().count(), 0);
            for step in secured.iter().chain(&returned) {
                assert!(incident.crew.contains(&step.actor));
                let crate_name = &step.cargo.as_ref().unwrap().1;
                assert!(step.detail.contains(crate_name.as_str()));
                assert!(incident.matches(data, crate_name));
            }
        }
        let reopened_at = reopened;
        let reopened = incident.reopened().unwrap();
        assert_eq!(Some(reopened.time), reopened_at);
        assert_eq!(reopened.actor, inspection.unwrap().0);
        assert_eq!(incident.inspection().unwrap().actor, reopened.actor);
        assert!(incident.hands().contains(&reopened.actor));
        assert!(incident.matches(data, &data.people[reopened.actor].name));
        assert!(incident.matches(data, "pier walk"));
        assert!(incident.matches(data, "working APRON"));
        assert!(!incident.matches(data, "festival"));
        assert!(!incident.headline().contains("closed"));
        sim.check();
    }

    // The preview advances straight to the requested minute for a capture.
    let mut preview = Sim::new(SEED, VILLAGE);
    let data = &preview.state().data;
    let mut expected: Vec<_> = preview
        .things()
        .iter()
        .filter(|thing| data.thing_kinds[thing.kind].key == "dock-crate")
        .map(|thing| thing.serial)
        .collect();
    assert_eq!(expected.len(), 3);
    // The spare hinge pin is staged in the dry yard before the storm.
    let spare = data
        .things
        .iter()
        .position(|thing| thing.key == "bay-gangway-spare")
        .unwrap();
    expected.push(spare as u32);
    expected.sort_unstable();
    preview.advance(2130);
    let yard = preview
        .state()
        .data
        .rooms
        .iter()
        .position(|r| r.key == "bay-pier-walk")
        .unwrap();
    assert_eq!(preview.bay_apron_status(), ApronStatus::Flooded);
    assert_eq!(preview.things_at(Place::Room(yard)), expected);

    if let Some(path) = trace_path {
        let path = Path::new(&path);
        let mut out = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
        for event in trace {
            serde_json::to_writer(&mut out, &event).unwrap();
            writeln!(&mut out).unwrap();
        }
        out.flush().unwrap();
        let frames_path = path.with_file_name("apron-snapshots.json");
        serde_json::to_writer_pretty(std::fs::File::create(frames_path).unwrap(), &frames).unwrap();
    }
}
