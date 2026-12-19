use sim_core::{Act, Event, Owner, Payload, Place, Sim, VILLAGE};
use std::io::Write;

#[test]
fn joy_asks_teo_and_moves_one_belonging() {
    let mut sim = Sim::new(42, VILLAGE);
    let data = &sim.state().data;
    let id = |name| data.people.iter().position(|p| p.name == name).unwrap();
    let (joy, teo, sam) = (id("Joy Lim"), id("Teo Ware"), id("Sam Lim"));
    let nora = id("Nora Tan");
    let from = data.people[joy].home;
    let venue = data.people[teo].job;
    let to = data
        .rooms
        .iter()
        .position(|r| r.key == "bay-council-bedroom")
        .unwrap();
    assert!(sim.household(to).is_empty());
    let kit = sim
        .things()
        .iter()
        .find(|t| t.owner == Owner::Person(joy) && t.place == Place::Room(from))
        .unwrap()
        .serial;

    let mut trace = Vec::<Event>::new();
    let mut reserved = false;
    let mut stair_leg = false;
    for minute in 1..=1440 {
        sim.advance(minute);
        for e in &sim.state().events {
            if trace.last().is_some_and(|last| e.id <= last.id) {
                continue;
            }
            if matches!(e.payload, Payload::RoomMove { thing, .. } | Payload::Object { thing, .. } if thing == kit)
            {
                trace.push(e.clone());
            }
        }
        if !reserved && trace.iter().any(|e| e.kind == "reserved") {
            assert_eq!(sim.state().data.people[joy].home, from);
            assert_eq!(sim.get(joy).partner, Some(teo));
            assert_eq!(sim.get(teo).partner, Some(joy));
            assert!(!sim.state().data.can_enter(joy, to));
            let (state, agents) = sim.snapshot();
            sim = Sim::restore(state, agents).unwrap();
            reserved = true;
        }
        if !stair_leg && sim.get(joy).act == Act::Travel && sim.get(joy).target == to {
            assert_eq!(sim.thing(kit).unwrap().place, Place::Carried(joy));
            assert_eq!(sim.get(joy).room, venue);
            assert_eq!(sim.inbound()[to], 1);
            let (state, agents) = sim.snapshot();
            sim = Sim::restore(state, agents).unwrap();
            stair_leg = true;
        }
        if trace.iter().any(|e| e.kind == "moved") {
            break;
        }
    }
    for event in &trace {
        println!("{} {}", event.time, event.detail);
    }
    if let Some(path) = std::env::var_os("ISLE_ROOM_MOVE_TRACE") {
        let mut out = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
        for e in &trace {
            serde_json::to_writer(&mut out, e).unwrap();
            writeln!(out).unwrap();
        }
        out.flush().unwrap();
    }
    let advice = trace
        .iter()
        .find(|e| e.kind == "advice")
        .expect("Joy asks Teo in person");
    assert_eq!(
        (advice.actor, advice.peer, advice.room),
        (joy, Some(teo), venue)
    );
    assert!(reserved && stair_leg);
    assert!(!sim.state().data.can_enter(sam, to));
    assert_eq!(sim.household(to), [joy]);
    assert_eq!(sim.state().data.bed(joy), Some(0));
    assert!(sim.occupants(to).contains(&joy));
    assert_eq!(sim.thing(kit).unwrap().place, Place::Room(to));
    assert_eq!(sim.thing(kit).unwrap().owner, Owner::Person(joy));
    assert!(sim.household(from).contains(&sam));
    assert!(sim.audit().is_empty(), "{:?}", sim.audit());

    // Give the same conversation two prospective residents. Both have the
    // trusted advisors at the same venue and one object each. They finish waiting together.
    let fixture = || {
        let (mut state, mut agents) = Sim::initial_state(42, VILLAGE);
        state.data.people[sam].dislikes = "noise".into();
        state.data.people[sam].friend = nora;
        let bond = agents[joy].bonds[&teo].clone();
        agents[sam].bonds.insert(nora, bond);
        let bond = agents[teo].bonds[&joy].clone();
        agents[nora].bonds.insert(sam, bond);
        let mut other_kit = state
            .things
            .iter()
            .find(|t| t.serial == kit)
            .unwrap()
            .clone();
        other_kit.serial = state.thing_next;
        other_kit.owner = Owner::Person(sam);
        state.thing_next += 1;
        state.things.push(other_kit);
        for (i, end) in [(joy, 501), (sam, 501), (teo, 570), (nora, 570)] {
            let a = &mut agents[i];
            a.act = if i == teo || i == nora {
                Act::Work
            } else {
                Act::Wait
            };
            a.room = venue;
            a.target = venue;
            a.hunger = 0;
            a.start = 500;
            a.end = end;
        }
        state.clock.now = 500;
        // Keep all other activity outside this one-minute probe.
        for (i, a) in agents.iter_mut().enumerate() {
            if i != joy && i != sam && i != teo && i != nora {
                a.end = a.end.max(502);
            }
        }
        (state, agents)
    };
    let (state, agents) = fixture();
    let mut race = Sim::restore(state, agents).unwrap();
    race.advance(501);
    let housing: Vec<_> = race
        .state()
        .events
        .iter()
        .filter(|e| e.system == "housing")
        .collect();
    assert_eq!(housing.iter().filter(|e| e.kind == "reserved").count(), 1);
    assert!(housing.iter().any(|e| e.actor == sam && e.kind == "taken"));

    let (state, mut agents) = fixture();
    agents[joy].bonds.get_mut(&sam).unwrap().trust = 40;
    let mut control = Sim::restore(state, agents).unwrap();
    control.advance(501);
    assert!(
        control
            .state()
            .events
            .iter()
            .any(|e| e.actor == joy && e.kind == "stayed")
    );
    assert_eq!(control.state().data.people[joy].home, from);
    assert_eq!(control.thing(kit).unwrap().place, Place::Room(from));
    assert!(
        control
            .state()
            .events
            .iter()
            .any(|e| e.actor == sam && e.kind == "reserved")
    );
}
