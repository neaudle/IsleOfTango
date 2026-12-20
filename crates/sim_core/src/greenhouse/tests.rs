use super::*;

/// Every unit of an item on the island: in containers and in hands.
fn held(sim: &Sim, item: Id) -> usize {
    sim.s
        .container_inventory
        .iter()
        .map(|c| c[item].count)
        .sum::<usize>()
        + sim
            .agents
            .iter()
            .map(|a| a.inventory[item].count)
            .sum::<usize>()
}

/// Run the island until one of the resident's own events matches, at most
/// `hours` on. Every event of theirs seen on the way goes on the trace.
fn until(
    sim: &mut Sim,
    i: Id,
    hours: u64,
    trace: &mut Vec<String>,
    want: impl Fn(&Sim, &Event) -> bool,
) -> Event {
    let limit = sim.s.clock.now + hours * 60;
    let mut last = sim.s.stats.events;
    while sim.s.clock.now < limit {
        let next = sim.s.clock.queue.first().unwrap().0;
        sim.advance(next.clamp(sim.s.clock.now + 1, limit));
        let new: Vec<Event> = sim
            .s
            .events
            .iter()
            .filter(|e| e.id > last && e.actor == i)
            .cloned()
            .collect();
        last = sim.s.stats.events;
        for e in new {
            if matches!(e.system.as_str(), "greenhouse" | "chore" | "items") {
                trace.push(e.detail.clone());
            }
            if want(sim, &e) {
                return e;
            }
        }
    }
    panic!("nothing came within {hours} hours:\n{}", trace.join("\n"));
}

fn chore_event(sim: &Sim, e: &Event, key: &str, stage: ChoreStage) -> bool {
    matches!(e.payload, Payload::Chore { chore, stage: s, .. }
        if sim.s.data.chores[chore].key == key && s == stage)
}

/// Seed 42, one opt-in bed in a named grower's home: the grower is assigned
/// to tend it, sows it from the tin with their own household's kelp, cuts
/// the ripe greens into their larder, tosses them into a salad and eats it.
/// The greens are credited once, the salad uses them up, and a second salad
/// cannot be made from them. The default world beside it has no bed.
#[test]
fn hydroponic_bed_to_meal() {
    let mut sim = Sim::new(42, VILLAGE);
    // The untouched default world: no bed, nobody assigned, no greens.
    assert!(sim.s.beds.is_empty() && sim.s.assigned.is_empty());
    let id = |sim: &Sim, k| sim.s.data.item_id(k).unwrap();
    let (kelp, greens, salad) = (
        id(&sim, "dried-kelp"),
        id(&sim, "salad-greens"),
        id(&sim, "green-salad"),
    );
    assert_eq!((held(&sim, greens), held(&sim, salad)), (0, 0));
    let grower = (0..sim.s.data.people.len())
        .find(|&i| {
            let home = sim.s.data.people[i].home;
            sim.s.data.people[i].machine.is_none()
                && sim.larder(home).is_some()
                && sim.stores_of(home, kelp) >= 2
        })
        .expect("a household with kelp in store");
    let name = sim.s.data.people[grower].name.clone();
    let home = sim.s.data.people[grower].home;
    let larder = sim.larder(home).unwrap();
    // A quick crop so the whole cycle fits in a short window.
    let mut bed = sim.salad_bed(grower).unwrap();
    bed.grow_minutes = 120;
    bed.dose_minutes = 180;
    let b = sim.install_grow_bed(bed);
    let mut trace = vec![];

    // Sow.
    let kelp_before = sim.stores_of(home, kelp);
    assert!(sim.assign_chore(grower, "tend-the-grow-bed"));
    let sown = until(&mut sim, grower, 30, &mut trace, |_, e| {
        e.system == "greenhouse" && e.kind == "sown"
    });
    assert_eq!(sown.room, home);
    assert!(sim.s.beds[b].sown && sim.s.beds[b].seeds == 1);
    assert!(
        sim.stores_of(home, kelp) < kelp_before,
        "the dose came from home"
    );
    let sown_at = sim.s.clock.now;
    assert_eq!(held(&sim, greens), 0, "nothing to cut yet");

    // Let it grow on its dose, then cut it.
    sim.advance(sown_at + 120);
    assert_eq!(sim.bed_act(b, home), Some(BedAct::Harvest));
    assert!(sim.assign_chore(grower, "tend-the-grow-bed"));
    let cut = until(&mut sim, grower, 30, &mut trace, |_, e| {
        e.system == "greenhouse" && e.kind == "harvested"
    });
    let Payload::Item {
        item,
        container,
        quantity,
        used: false,
    } = cut.payload
    else {
        panic!("a harvest moves goods: {cut:?}");
    };
    assert_eq!((item, quantity, container), (greens, 2, Some(larder)));
    assert_eq!(held(&sim, greens), 2);
    assert_eq!(sim.s.container_inventory[larder][greens].count, 2);
    assert_eq!((sim.s.beds[b].harvests, sim.s.beds[b].seeds), (1, 2));
    assert!(sim.bed_act(b, home) != Some(BedAct::Harvest));

    // Tending again does not cut the same crop twice.
    assert!(sim.assign_chore(grower, "tend-the-grow-bed"));
    until(&mut sim, grower, 30, &mut trace, |sim, e| {
        e.system == "greenhouse" || chore_event(sim, e, "tend-the-grow-bed", ChoreStage::Failed)
    });
    assert_eq!(held(&sim, greens), 2, "greens are credited once");
    assert_eq!(sim.s.beds[b].harvests, 1);

    // The greens go into a salad through the ordinary cook chore.
    assert!(sim.assign_chore(grower, "toss-a-green-salad"));
    until(&mut sim, grower, 30, &mut trace, |sim, e| {
        chore_event(sim, e, "toss-a-green-salad", ChoreStage::Done)
    });
    assert_eq!(held(&sim, greens), 0, "the salad used the greens up");
    assert_eq!(held(&sim, salad), 2);

    // A second salad cannot be made from the same greens.
    assert!(sim.assign_chore(grower, "toss-a-green-salad"));
    until(&mut sim, grower, 30, &mut trace, |sim, e| {
        chore_event(sim, e, "toss-a-green-salad", ChoreStage::Failed)
            || chore_event(sim, e, "toss-a-green-salad", ChoreStage::Done)
    });
    assert_eq!((held(&sim, greens), held(&sim, salad)), (0, 2));

    // And the grower sits down to it at home.
    sim.assign_home_meal(grower, salad);
    until(&mut sim, grower, 30, &mut trace, |_, e| {
        e.system == "items"
            && e.kind == "use"
            && matches!(e.payload, Payload::Item { item, .. } if item == salad)
    });
    assert_eq!(held(&sim, salad), 1);

    let trace = trace.join("\n");
    let larder_name = &sim.s.data.containers[larder].name;
    assert!(
        trace.contains(&format!("{name} harvested 2 salad greens"))
            && trace.contains(&format!("into the {larder_name}")),
        "the trace names the grower, the greens and where they went:\n{trace}"
    );
    assert!(trace.contains("green salad"), "{trace}");
    eprintln!("{trace}");
    sim.check();
}
