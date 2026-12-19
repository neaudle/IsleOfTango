use sim_core::{Act, Event, Payload, Place, Sim};
use std::io::{BufWriter, Write};

fn vessel_serials(sim: &Sim) -> Vec<u32> {
    sim.things()
        .iter()
        .filter(|v| sim.state().data.thing_kinds[v.kind].class == "vessel")
        .map(|v| v.serial)
        .collect()
}

#[test]
fn tess_waits_for_a_real_boat_and_returns_in_cormorant() {
    let mut traces = Vec::new();
    for control in [false, true] {
        let mut sim = Sim::boat_assist_scene(control);
        let start = sim.state().clock.now;
        let (&tess, call) = sim.state().boat_assists.iter().next().unwrap();
        let (boat, water, fault, incident) = (call.boat, call.water, call.fault, call.incident);
        let harbor = sim.state().data.rooms[water].parent;
        assert_eq!(sim.state().data.people[tess].name, "Tess Pike");
        // The skiff she draws depends on who took which boat earlier in the
        // week; the launch below proves it is the one she sailed out in.
        assert_eq!(
            sim.things().iter().find(|v| v.serial == boat).unwrap().user,
            Some(tess)
        );

        let serials = vessel_serials(&sim);
        let launch = sim
            .state()
            .events
            .iter()
            .rev()
            .find(|e| {
                e.actor == tess
                    && matches!(e.payload, Payload::Voyage { thing, to, .. }
                if thing == boat && to == water)
            })
            .expect("Tess actually sailed out before the breakdown")
            .clone();
        let mut events = Vec::<Event>::new();
        let mut last_id = incident - 1;
        let mut saw_wait = false;
        let mut saw_outbound = false;
        let mut saw_alongside = false;
        let mut saw_return = false;
        let mut home = false;
        let mut resumed = false;

        for minute in start..start + 1440 {
            sim.advance(minute);
            let mut new: Vec<_> = sim
                .state()
                .events
                .iter()
                .filter(|e| {
                    e.id > last_id
                        && (e.id == incident
                            || matches!(e.payload,
                    Payload::BoatAssist { incident: id, .. } if id == incident))
                })
                .cloned()
                .collect();
            if let Some(event) = new.last() {
                last_id = event.id;
            }
            home |= new.iter().any(|e| e.kind == "home");
            events.append(&mut new);

            // Save and resume mid-incident: while a helper is alongside, or
            // while the control waits after shore has noticed her.
            let checkpoint = sim.state().boat_assists.get(&tess).is_some_and(|call| {
                if control {
                    call.noticed && call.latest.kind == "waiting"
                } else {
                    call.latest.kind == "alongside"
                }
            });
            if checkpoint && !resumed {
                let call = &sim.state().boat_assists[&tess];
                assert_eq!(call.responder.is_none(), control);
                let (state, agents) = sim.snapshot();
                sim = Sim::restore(state, agents).expect("the incident survives a saved game");
                resumed = true;
            }
            let a = sim.get(tess);
            let original = sim.things().iter().find(|v| v.serial == boat).unwrap();
            if let Some(call) = sim.state().boat_assists.get(&tess) {
                assert_eq!(a.boat, Some(boat));
                assert_eq!(original.user, Some(tess));
                assert_eq!(original.place, Place::Room(water));
                if !call.repaired {
                    assert_eq!((a.room, a.act), (water, Act::Wait));
                    assert!(original.defects.contains(&(fault, start)));
                    saw_wait |= call.noticed && call.responder.is_none();
                }
                if let Some((helper, craft)) = call.responder {
                    assert_ne!(boat, craft);
                    let h = sim.get(helper);
                    let v = sim.things().iter().find(|v| v.serial == craft).unwrap();
                    if !call.repaired {
                        assert_eq!(h.boat, Some(craft));
                        assert_eq!(v.user, Some(helper));
                    }
                    saw_outbound |= (h.room, h.target, h.act) == (harbor, water, Act::Travel);
                    saw_alongside |= (h.room, h.act) == (water, Act::Wait) && !call.repaired;
                }
                saw_return |=
                    (a.room, a.target, a.act) == (water, harbor, Act::Travel) && call.repaired;
            }
            if home {
                assert_eq!(original.place, Place::Room(harbor));
                assert_eq!(original.user, None);
                assert!(!original.defects.contains(&(fault, start)));
                assert_eq!(a.room, harbor);
                break;
            }
        }
        eprintln!(
            "control={control} {:?}",
            events
                .iter()
                .map(|e| (e.time, &e.kind, &e.detail))
                .collect::<Vec<_>>()
        );
        assert!(resumed, "the incident was saved and resumed mid-way");
        assert!(saw_outbound && saw_alongside && saw_return && home);
        if control {
            assert!(saw_wait, "the control must wait after shore notices");
        }
        assert_eq!(vessel_serials(&sim), serials);
        for pair in events.windows(2) {
            assert!(pair[1].parents.contains(&pair[0].id));
        }
        events.insert(0, launch);
        traces.push(events);
    }
    if let Some(path) = std::env::var_os("BOAT_ASSIST_EVENT_TRACE") {
        let path = std::path::PathBuf::from(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut out = BufWriter::new(std::fs::File::create(path).unwrap());
        for (control, events) in [false, true].into_iter().zip(traces) {
            for event in events {
                let mut row = serde_json::to_value(event).unwrap();
                row["scenario"] = if control {
                    "no-ready-boat"
                } else {
                    "supported"
                }
                .into();
                serde_json::to_writer(&mut out, &row).unwrap();
                writeln!(out).unwrap();
            }
        }
        out.flush().unwrap();
    }
}
