//! One seeded winter of the berry picker's second trade: the gathering season
//! ends, Leo Orr walks down to the Kelp shed and mends its worn gear with rope
//! and wood from the store, and goes back to the meadow when the berries return.
//!
//! `ISLE_SECOND_TRADE_TRACE=path.jsonl` writes the followed events, one JSON
//! object per line, and `second-trade-frames.json` beside it with where Leo is
//! at the moments worth a look.

use serde_json::json;
use sim_core::{Act, Owner, Payload, Place, Sim, VILLAGE};
use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;

const SEED: u64 = 42;
/// Far enough for the berries to come back on this seed (day 186).
const LAST_DAY: u64 = 200;

#[test]
fn berry_picker_mends_kelp_gear_in_winter_and_picks_again_in_spring() {
    let trace_path = std::env::var_os("ISLE_SECOND_TRADE_TRACE");
    let mut sim = Sim::new(SEED, VILLAGE);
    let d = sim.state().data.clone();
    let leo = d.people.iter().position(|p| p.name == "Leo Orr").unwrap();
    let meadow = d.people[leo].job;
    let host = d
        .rooms
        .iter()
        .position(|r| r.key == "bay-kelp-shed")
        .unwrap();
    let berries = d
        .resources
        .iter()
        .position(|r| r.key == "wild-berries")
        .unwrap();
    let crew: BTreeSet<_> = (0..d.people.len())
        .filter(|&i| d.people[i].job == host && d.people[i].machine.is_none())
        .collect();
    assert_eq!(d.people[leo].role, "berry picker");
    assert!(!crew.contains(&leo) && !crew.is_empty());
    let gear: BTreeSet<u32> = sim
        .things()
        .iter()
        .filter(|r| r.owner == Owner::Workplace(host))
        .map(|r| r.serial)
        .collect();

    let mut trace = vec![];
    let mut frames = vec![];
    let mut last = 0;
    let mut last_harvest = None;
    let mut ended = None;
    let mut opened = None;
    let mut shifts = vec![];
    let mut closed = None;
    let mut resumed = None;
    let mut spring_harvests = 0;
    let mut walked_to_shed = false;
    let mut worked_at_shed = 0;
    let mut restored = false;
    let mut broke = vec![];
    'run: for day in 0..LAST_DAY {
        for hour in 0..24 {
            let minute = day * 1440 + hour * 60 + 60;
            sim.advance(minute);
            let new: Vec<_> = sim
                .state()
                .events
                .iter()
                .filter(|e| e.id > last)
                .cloned()
                .collect();
            last = sim.state().stats.events;
            for e in new {
                let keep = match &e.payload {
                    Payload::SecondTrade {
                        home,
                        host: h,
                        thing,
                        inputs,
                        left,
                    } if e.actor == leo => {
                        assert_eq!((*home, *h), (meadow, host));
                        match e.kind.as_str() {
                            "gathering_ended" => {
                                assert!(ended.is_none(), "one season end");
                                assert!(e.parents.contains(&last_harvest.unwrap()));
                                ended = Some(e.id);
                            }
                            "second_trade_begins" => {
                                assert!(e.parents.contains(&ended.unwrap()));
                                opened = Some(e.id);
                            }
                            "second_shift" => {
                                assert!(e.parents.contains(&opened.unwrap()));
                                assert_eq!(e.room, host, "the shift is worked at the shed");
                                if let Some(serial) = thing {
                                    assert!(gear.contains(serial));
                                    assert!(!inputs.is_empty(), "a mend takes material");
                                    let r = sim.thing(*serial).unwrap();
                                    // Mended to full; the crew may have used it since.
                                    let full = d.items[r.item.unwrap()].uses as i32;
                                    assert_eq!(*left, full);
                                    assert!(r.left <= full);
                                    let Place::Stored(c) = r.place else {
                                        panic!("the mended tool goes back in the cabinet")
                                    };
                                    assert_eq!(d.containers[c].room, Some(host));
                                    shifts.push((e.time, *serial));
                                }
                            }
                            "second_trade_ends" => {
                                assert!(e.parents.contains(&opened.unwrap()));
                                closed = Some(e.id);
                            }
                            "gathering_resumed" => {
                                assert!(e.parents.contains(&closed.unwrap()));
                                resumed = Some(e.id);
                            }
                            other => panic!("unexpected {other}"),
                        }
                        true
                    }
                    Payload::Harvest {
                        resource: Some(r), ..
                    } if *r == berries && e.actor == leo => {
                        last_harvest = Some(e.id);
                        if closed.is_some() {
                            spring_harvests += 1;
                        } else {
                            assert!(opened.is_none(), "no picking during the trade");
                        }
                        true
                    }
                    Payload::Decision(plan) if e.actor == leo => {
                        plan.act == Act::Work && plan.to == host
                    }
                    Payload::Duty { .. } | Payload::Wage { .. } if e.actor == leo => e.room == host,
                    Payload::Object { thing, .. } if gear.contains(thing) => {
                        if e.kind == "broke" {
                            broke.push(*thing);
                        }
                        e.kind == "broke" || e.actor == leo
                    }
                    _ => false,
                };
                if keep {
                    let mut record = serde_json::to_value(&e).unwrap();
                    record["seed"] = json!(SEED);
                    record["day"] = json!(e.time / 1440);
                    record["clock"] =
                        json!(format!("{:02}:{:02}", e.time % 1440 / 60, e.time % 60));
                    record["resident"] = json!(d.people[e.actor].name);
                    record["room_name"] = json!(d.rooms[e.room].name);
                    trace.push(record);
                }
            }
            let a = sim.get(leo);
            if opened.is_some() && closed.is_none() {
                if a.act == Act::Travel && sim.second_shift_host(leo) == Some(host) {
                    walked_to_shed |= a.target == host
                        || sim
                            .state()
                            .data
                            .route_for(leo, a.target, host)
                            .is_some_and(|r| r.len() < 4);
                }
                if a.act == Act::Work && a.room == host {
                    worked_at_shed += 1;
                    let alongside: Vec<_> = crew
                        .iter()
                        .filter(|&&j| sim.get(j).room == host)
                        .map(|&j| d.people[j].name.clone())
                        .collect();
                    frames.push(json!({"minute": minute, "day": day,
                        "leo_room": d.rooms[a.room].name, "act": format!("{:?}", a.act),
                        "shift_began": a.start, "shift_ends": a.end, "crew_in_shed": alongside}));
                }
            }
            // The trade survives a save in the middle of a shift.
            if !restored && a.act == Act::Work && a.room == host {
                let (state, agents) = sim.snapshot();
                sim = Sim::restore(state, agents).unwrap();
                restored = true;
            }
            if resumed.is_some() && spring_harvests >= 3 {
                break 'run;
            }
        }
    }

    assert!(ended.is_some(), "the gathering season ended");
    assert!(opened.is_some(), "a second trade opened");
    assert!(walked_to_shed, "Leo walked to the Kelp shed");
    assert!(worked_at_shed > 0, "Leo was seen at work in the Kelp shed");
    assert!(!shifts.is_empty(), "the winter shifts mended gear");
    assert!(restored);
    assert!(
        closed.is_some() && resumed.is_some(),
        "Leo went back to picking"
    );
    assert!(spring_harvests >= 3);
    assert_eq!(sim.second_shift_host(leo), None);
    let t = sim.second_trade().unwrap();
    assert_eq!(t.mended.len(), shifts.len());
    assert!(t.shifts as usize >= shifts.len());
    // Every mended tool is still in the shed's cabinet: none wore out and was thrown away.
    for &(_, serial) in &shifts {
        assert!(!broke.contains(&serial));
        assert!(sim.thing(serial).is_some());
    }
    assert!(
        sim.state().resources[berries].source >= d.resources[berries].limit / 4,
        "the patch keeps its winter reserve"
    );
    sim.check();

    if let Some(path) = trace_path {
        let path = Path::new(&path);
        let mut out = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
        for event in &trace {
            serde_json::to_writer(&mut out, event).unwrap();
            writeln!(&mut out).unwrap();
        }
        out.flush().unwrap();
        serde_json::to_writer_pretty(
            std::fs::File::create(path.with_file_name("second-trade-frames.json")).unwrap(),
            &frames,
        )
        .unwrap();
    }
}

#[test]
fn bay_and_reach_gatherers_mend_their_own_hosts_gear_and_return() {
    let mut sim = Sim::new(SEED, VILLAGE);
    let data = sim.state().data.clone();
    let room = |key: &str| data.rooms.iter().position(|r| r.key == key).unwrap();
    let crop = |key: &str| data.resources.iter().position(|r| r.key == key).unwrap();
    let resident = |name: &str| data.people.iter().position(|p| p.name == name).unwrap();
    let cast = [
        (
            resident("Leo Orr"),
            crop("wild-berries"),
            room("bay-kelp-shed"),
        ),
        (
            resident("Sol Pike"),
            crop("sea-beet"),
            room("reach-cooperative"),
        ),
    ];
    assert_eq!(data.resources[cast[1].1].work, room("reach-hall-yard"));

    let mut last = 0;
    let mut traces = [Vec::new(), Vec::new()];
    let mut restored = false;
    for minute in (60..=LAST_DAY * 1440).step_by(60) {
        sim.advance(minute);
        for event in sim.state().events.iter().filter(|e| e.id > last) {
            for (index, &(worker, crop, _)) in cast.iter().enumerate() {
                if event.actor == worker
                    && match event.payload {
                        Payload::SecondTrade { .. } => true,
                        Payload::Harvest { resource, .. } => resource == Some(crop),
                        _ => false,
                    }
                {
                    traces[index].push(event.clone());
                }
            }
        }
        last = sim.state().stats.events;
        if !restored
            && cast
                .iter()
                .all(|&(worker, _, host)| sim.second_shift_host(worker) == Some(host))
        {
            let before: Vec<_> = sim.second_trades().cloned().collect();
            let mut save = serde_json::to_value(sim.save_view()).unwrap();

            // The old seasonal object has the same Bay fields and no other crops.
            let reach = save[0]["seasonal"]
                .as_object_mut()
                .unwrap()
                .remove("other_crops")
                .unwrap();
            let (legacy, _): (sim_core::State, Vec<sim_core::Agent>) =
                serde_json::from_value(save.clone()).unwrap();
            assert_eq!(
                serde_json::to_value(legacy).unwrap()["seasonal"],
                save[0]["seasonal"]
            );

            save[0]["seasonal"]["other_crops"] = reach;
            let (state, agents) = serde_json::from_value(save).unwrap();
            sim = Sim::restore(state, agents).unwrap();
            assert_eq!(sim.second_trades().cloned().collect::<Vec<_>>(), before);
            restored = true;
        }
        if traces
            .iter()
            .all(|trace| trace.iter().any(|e| e.kind == "gathering_resumed"))
        {
            break;
        }
    }

    for ((worker, crop, host), trace) in cast.into_iter().zip(traces) {
        let name = &data.people[worker].name;
        let event = |kind: &str| {
            trace
                .iter()
                .find(|e| e.kind == kind)
                .unwrap_or_else(|| panic!("{name} has no {kind} event"))
        };
        let season_end = event("gathering_ended");
        let opened = event("second_trade_begins");
        let closed = event("second_trade_ends");
        let resumed = event("gathering_resumed");
        assert_eq!(opened.parents, [season_end.id]);
        assert_eq!(closed.parents, [opened.id]);
        assert!(resumed.parents.contains(&closed.id));
        assert!(closed.time / 1440 >= 151);
        let spring_pick = trace
            .iter()
            .find(|e| {
                e.id > closed.id
                    && matches!(e.payload, Payload::Harvest { resource: Some(r), .. } if r == crop)
            })
            .unwrap();
        assert!(resumed.parents.contains(&spring_pick.id));
        assert!(!trace.iter().any(|e| {
            opened.id < e.id && e.id < closed.id && matches!(e.payload, Payload::Harvest { .. })
        }));

        let Payload::SecondTrade {
            thing: Some(worn),
            left: before,
            ..
        } = opened.payload
        else {
            panic!("{name} started without a worn tool");
        };
        let shift = trace
            .iter()
            .find(|e| {
                e.kind == "second_shift"
                    && matches!(e.payload, Payload::SecondTrade { thing: Some(t), .. } if t == worn)
            })
            .unwrap_or_else(|| panic!("{name} never mended the tool that opened the trade"));
        let Payload::SecondTrade {
            home,
            host: at,
            inputs,
            left: full,
            ..
        } = &shift.payload
        else {
            unreachable!()
        };
        assert_eq!(
            (*home, *at, shift.room),
            (data.resources[crop].work, host, host)
        );
        assert!(!inputs.is_empty());
        assert!(shift.parents.contains(&opened.id));
        assert!(opened.id < shift.id && shift.id < closed.id);
        assert!((1..*full / 2).contains(&before));

        let trade = sim.second_trades().find(|t| t.worker == worker).unwrap();
        assert!(trade.mended.contains(&worn));
        assert_eq!(trade.ended, Some(closed.time));
        assert_eq!(sim.second_shift_host(worker), None);
        let tool = sim.thing(worn).expect("the mended tool still exists");
        assert_eq!(tool.owner, Owner::Workplace(host));
        assert_eq!(*full, data.items[tool.item.unwrap()].uses as i32);
    }
    assert!(restored, "both trades must be active in the same saved run");
    sim.check();
}
