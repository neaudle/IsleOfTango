use sim_core::{Act, Event, Payload, Place, Request, Sim, VILLAGE};

#[test]
fn tao_shows_ash_the_chisel_bench() {
    let mut sim = Sim::new(42, VILLAGE);
    sim.advance(500);
    let (mut state, mut agents) = sim.snapshot();
    let data = &state.data;
    let person = |name| data.people.iter().position(|p| p.name == name).unwrap();
    let (tao, ash) = (person("Tao Li"), person("Ash Dunn"));
    let room = data.people[tao].job;
    let recipe = data
        .recipes
        .iter()
        .position(|r| r.key == "stone-chisel")
        .unwrap();
    let specialty = data.recipes[recipe].specialty_id.unwrap();
    let need = data.specialties[specialty].teach_minutes;
    let chisel = data.recipes[recipe].output_item;
    let cabinet = data.recipes[recipe].output_container;
    let basalt = data.recipes[recipe].inputs[0].resource_id;
    let cable = data.recipes[recipe].inputs[1].resource_id;
    // A returning apprentice with prior shared work is one practice block
    // short of the existing threshold. Only the practical block can finish it.
    agents[ash].lessons.insert(specialty, need - 45);
    agents[ash].request = Some(Request {
        teacher: tao,
        specialty,
        lesson: 0,
        asked: 500,
    });
    for (i, act, end) in [(tao, Act::Work, 660), (ash, Act::Wait, 501)] {
        let a = &mut agents[i];
        a.act = act;
        a.room = room;
        a.target = room;
        a.plan = None;
        a.crossing = None;
        a.crowd_wait = None;
        a.start = 500;
        a.end = end;
        a.hunger = 0;
        a.fatigue = 0;
        a.strain = 0;
        a.cold = 0;
        a.ill_until = 0;
        a.duty = None;
    }
    // Give the pair an isolated allocation of two globally shared resources
    // for this short fixture. Other producers keep their current activities.
    for (i, a) in agents.iter_mut().enumerate() {
        let job = data.people[i].job;
        if i != tao
            && i != ash
            && (job == room
                || data.recipes.iter().any(|r| {
                    r.work_room == job
                        && r.inputs
                            .iter()
                            .any(|input| input.resource_id == basalt || input.resource_id == cable)
                }))
        {
            // A suspended producer no longer has a scheduled passage retry.
            if a.crowd_wait.take().is_some() {
                a.plan = None;
            }
            a.end = a.end.max(901);
        }
    }
    // Enough for two practice samples and a chisel, below the drill's needs.
    state.resources[basalt].stored = data.resources[basalt].daily_use + 8;
    state.resources[cable].stored = data.resources[cable].daily_use + 2;
    sim = Sim::restore(state, agents).unwrap();
    let initial = sim.state().resources[basalt].stored;

    sim.advance(501);
    let demo = sim
        .active_tool_lesson(ash)
        .expect("Ash starts by watching Tao");
    assert_eq!(demo.teacher, tao);
    assert!(!demo.practice);
    assert_eq!(sim.state().resources[basalt].stored, initial - 1);
    assert!(!sim.has_specialty(ash, specialty));
    sim.advance(546);
    let practice = sim
        .active_tool_lesson(ash)
        .expect("Ash takes a turn at the bench");
    assert_eq!(practice.teacher, tao);
    assert!(practice.practice);
    assert_eq!(sim.state().resources[basalt].stored, initial - 2);
    assert_eq!(sim.get(ash).lessons[&specialty], need - 45);

    // Save with the material in hand. In the control Tao is called away
    // before the work ends, leaving the allocated blank for another attempt.
    let (state, mut agents) = sim.snapshot();
    let mut uninterrupted = Sim::restore(state.clone(), agents.clone()).unwrap();
    let home = state.data.people[tao].home;
    agents[tao].room = home;
    agents[tao].target = home;
    agents[tao].act = Act::Rest;
    let mut absent = Sim::restore(state, agents).unwrap();
    absent.advance(591);
    assert!(!absent.has_specialty(ash, specialty));
    assert_eq!(absent.get(ash).lessons[&specialty], need - 45);
    assert_eq!(absent.state().resources[basalt].stored, initial - 2);
    assert!(
        absent
            .state()
            .events
            .iter()
            .any(|e| e.actor == ash && e.kind == "paused")
    );

    uninterrupted.advance(591);
    let sim = &mut uninterrupted;
    assert!(sim.has_specialty(ash, specialty));
    assert!(sim.get(ash).request.is_none());
    assert!(
        !sim.state().events.iter().any(|e| e.actor == ash
            && matches!(e.payload, Payload::Craft { recipe: r, .. } if r == recipe))
    );
    let qualification = sim
        .state()
        .events
        .iter()
        .find(|e| {
            e.actor == ash
                && matches!(e.payload, Payload::Learned { specialty: s } if s == specialty)
        })
        .unwrap()
        .id;

    let (mut state, mut agents) = sim.snapshot();
    agents[tao].room = home;
    agents[tao].target = home;
    agents[tao].act = Act::Rest;
    agents[tao].end = 900;
    // Make room for real production by setting the existing chisel out on
    // the workshop floor. Its serial and ownership stay in the world.
    let existing = state
        .things
        .iter_mut()
        .find(|t| t.item == Some(chisel) && t.place == Place::Stored(cabinet))
        .unwrap();
    existing.place = Place::Room(room);
    let previous_serial = existing.serial;
    let cable_before_solo = state.resources[cable].stored;
    let mut solo = Sim::restore(state, agents).unwrap();
    let made = loop {
        assert!(
            solo.state().clock.now < 900,
            "Ash did not make a chisel on the solo shift: {:?}",
            solo.state()
                .events
                .iter()
                .filter(|e| e.actor == ash && e.time >= 591)
                .map(|e| (&e.system, &e.kind))
                .collect::<Vec<_>>()
        );
        solo.advance(solo.state().clock.now + 1);
        if let Some(event) = solo.state().events.iter().find(|e| {
            e.actor == ash && matches!(e.payload, Payload::Craft { recipe: r, .. } if r == recipe)
        }) {
            break event.clone();
        }
    };
    assert!(made.id > qualification);
    assert_eq!(made.room, room);
    assert_ne!(solo.get(tao).room, room);
    assert!(made.time > 591);
    assert_eq!(solo.state().resources[basalt].stored, initial - 8);
    assert_eq!(solo.state().resources[cable].stored, cable_before_solo - 2);
    let made_serial = solo
        .things_at(Place::Stored(cabinet))
        .into_iter()
        .find(|&serial| solo.thing(serial).unwrap().item == Some(chisel))
        .unwrap();
    assert_ne!(made_serial, previous_serial);

    if let Some(path) = std::env::var_os("BENCH_EVENT_TRACE") {
        use std::io::Write;
        let mut file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
        let is_lesson = |e: &&Event| {
            matches!(e.payload, Payload::BenchLesson { .. })
                && (e.actor == ash || e.peer == Some(ash))
        };
        let write_event = |file: &mut std::io::BufWriter<_>, event: &Event, scenario: &str| {
            let data = &solo.state().data;
            let mut row = serde_json::to_value(event).unwrap();
            row["scenario"] = scenario.into();
            row["actor_name"] = data.people[event.actor].name.clone().into();
            row["room_name"] = data.rooms[event.room].name.clone().into();
            if let Some(peer) = event.peer {
                row["peer_name"] = data.people[peer].name.clone().into();
            }
            serde_json::to_writer(&mut *file, &row).unwrap();
            writeln!(file).unwrap();
        };
        for event in solo.state().events.iter().filter(|e| {
            is_lesson(e)
                || e.id == qualification
                || e.id == made.id
                || (e.actor == ash
                    && matches!(e.payload, Payload::Object { thing, .. } if thing == made_serial))
        }) {
            write_event(&mut file, event, "supervised then solo");
        }
        let paused = absent
            .state()
            .events
            .iter()
            .find(|e| e.actor == ash && e.kind == "paused")
            .unwrap();
        write_event(&mut file, paused, "mentor absent");
        file.flush().unwrap();
    }
}
