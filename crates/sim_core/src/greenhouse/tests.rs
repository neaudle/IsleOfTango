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
        let first_new = sim.s.events.partition_point(|e| e.id <= last);
        let new = sim.s.events.range(first_new..).filter(|e| e.actor == i);
        last = sim.s.stats.events;
        for e in new {
            if matches!(e.system.as_str(), "greenhouse" | "chore" | "items") {
                trace.push(e.detail.clone());
            }
            if want(sim, e) {
                return e.clone();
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
/// cannot be made from them. The co-op beds in the ordinary world start unsown.
#[test]
fn hydroponic_bed_to_meal() {
    let sim = Sim::new(42, VILLAGE);
    assert!(sim.s.beds.iter().all(|bed| !bed.sown) && sim.s.assigned.is_empty());
    let id = |sim: &Sim, k| sim.s.data.item_id(k).unwrap();
    let (kelp, greens, salad) = (
        id(&sim, "dried-kelp"),
        id(&sim, "salad-greens"),
        id(&sim, "green-salad"),
    );
    assert_eq!((held(&sim, greens), held(&sim, salad)), (0, 0));
    let mut sim = Sim::hydroponic_scene(42, false).expect("sown in Preview");
    let mut poor = Sim::hydroponic_scene(42, true).expect("matched sowing");
    let b = 0;
    let grower = sim.s.beds[b].keeper;
    let name = sim.s.data.people[grower].name.clone();
    let home = sim.s.data.people[grower].home;
    let larder = sim.larder(home).unwrap();
    let mut trace = vec![];
    let sown_at = sim.s.beds[b].since;
    assert_eq!(poor.s.beds[b].since, sown_at);
    assert_eq!(poor.s.beds[b].keeper, grower);
    assert_eq!(sim.s.beds[b].seeds, 1);
    assert_eq!(
        sim.s.events.iter().filter(|e| e.system == "greenhouse" && e.kind == "sown"
            && matches!(e.payload, Payload::Item {item, quantity: 1, used: true, ..} if item == kelp))
            .count(), 1
    );
    assert_eq!(held(&sim, greens), 0, "nothing to cut yet");

    for (after, stage) in [
        (30, CropStage::Germinating),
        (180, CropStage::Seedling),
        (450, CropStage::Leafing),
        (660, CropStage::Mature),
    ] {
        sim.advance(sown_at + after);
        assert_eq!(sim.s.beds[b].stage(), stage);
    }
    // Save between growth steps, then compare the resumed lot and resources
    // with the uninterrupted run at the same observation minute.
    sim.advance(sown_at + 667);
    let mut resumed = round_trip(&sim);
    let compare_at = sown_at + COMPARE_AFTER_SOWING;
    sim.advance(compare_at);
    resumed.advance(compare_at);
    poor.advance(compare_at);
    assert_eq!(sim.s.beds, resumed.s.beds);
    assert_eq!(sim.s.container_inventory, resumed.s.container_inventory);
    assert_eq!(sim.s.beds[b].stage(), CropStage::Harvestable);
    assert_eq!(poor.s.beds[b].stage(), CropStage::Seedling);
    assert_ne!(poor.bed_act(b, home), Some(BedAct::Harvest));
    assert_eq!(held(&poor, greens), 0);
    poor.advance(sown_at + 3 * 1440);
    assert_eq!(poor.s.beds[b].stage(), CropStage::Senescent);
    assert_eq!(poor.bed_act(b, home), Some(BedAct::Clear));

    let mut sim = resumed;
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
    assert_eq!((sim.s.beds[b].harvests, sim.s.beds[b].seeds), (1, 1));
    let mut sim = round_trip(&sim);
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
    let cooked = until(&mut sim, grower, 30, &mut trace, |sim, e| {
        chore_event(sim, e, "toss-a-green-salad", ChoreStage::Done)
    });
    assert_eq!(held(&sim, greens), 0, "the salad used the greens up");
    assert_eq!(held(&sim, salad), 2);

    // Other household members can eat from the larder between checkpoints.
    let portions_eaten = |sim: &Sim| {
        sim.s
            .events
            .iter()
            .filter(|e| e.id > cooked.id && e.system == "items" && e.kind == "use")
            .filter_map(|e| match e.payload {
                Payload::Item {
                    item,
                    quantity,
                    used: true,
                    ..
                } if item == salad => Some(quantity),
                _ => None,
            })
            .sum::<usize>()
    };

    // Serve the grower while the salad is still available in the larder.
    sim.assign_home_meal(grower, salad);
    until(&mut sim, grower, 30, &mut trace, |_, e| {
        e.system == "items"
            && e.kind == "use"
            && e.room == home
            && matches!(e.payload, Payload::Item { item, used: true, .. } if item == salad)
    });
    assert_eq!(held(&sim, salad) + portions_eaten(&sim), 2);

    // A second salad cannot be made from the same greens.
    assert!(sim.assign_chore(grower, "toss-a-green-salad"));
    let second = until(&mut sim, grower, 30, &mut trace, |sim, e| {
        chore_event(sim, e, "toss-a-green-salad", ChoreStage::Failed)
            || chore_event(sim, e, "toss-a-green-salad", ChoreStage::Done)
    });
    assert!(chore_event(
        &sim,
        &second,
        "toss-a-green-salad",
        ChoreStage::Failed
    ));
    assert_eq!(
        sim.get(grower).lacks,
        Some((Lack::Item(greens), second.time))
    );
    assert_eq!(
        (held(&sim, greens), held(&sim, salad) + portions_eaten(&sim)),
        (0, 2)
    );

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

/// The co-op greenhouse benches, apart from any household windowsill beds
/// that ordinary gardeners keep at home in the same world.
fn coop_beds(sim: &Sim) -> Vec<usize> {
    (0..sim.s.beds.len())
        .filter(|&b| sim.s.data.rooms[sim.s.beds[b].room].key == COOP_GREENHOUSE)
        .collect()
}

fn round_trip(sim: &Sim) -> Sim {
    let bytes = serde_json::to_vec(&sim.save_view()).unwrap();
    let (state, agents) = serde_json::from_slice(&bytes).unwrap();
    Sim::restore(state, agents).unwrap()
}

#[test]
fn paid_greenhouse_delivers_after_restore() {
    let mut sim = Sim::new(42, ISLAND);
    let keeper = sim.s.beds[0].keeper;
    assert_eq!(sim.s.data.people[keeper].name, "Nell Bell");
    assert_eq!(coop_beds(&sim), [0, 1]);
    assert!(sim.s.assigned.is_empty());
    sim.advance(4 * 1440);
    assert!(sim.s.beds[0].cohort.is_some());
    assert_ne!(sim.s.beds[0].since, sim.s.beds[1].since);
    assert!(sim.get(keeper).money > 0);

    let (state, agents) = sim.save_view();
    let mut resumed = Sim::restore(state.clone(), agents.to_vec()).expect("resume greenhouse");
    let end = 12 * 1440;
    sim.advance(end);
    resumed.advance(end);
    assert_eq!(sim.s.beds, resumed.s.beds);
    assert_eq!(sim.s.container_inventory, resumed.s.container_inventory);
    let backed = &resumed.s.beds[0];
    assert!(backed.harvests > resumed.s.beds[1].harvests);
    assert!(resumed.s.orders.iter().any(|order| {
        order.part == backed.crop && order.depot == backed.room && order.filled.is_some()
    }));
}

fn greenhouse_outage_setup(start: Minute) -> Sim {
    let mut sim = Sim::new(42, ISLAND);
    sim.advance(start);
    let keeper = sim.s.beds[0].keeper;
    let room = sim.s.beds[0].room;
    let coop = coop_beds(&sim);
    assert_eq!(coop, [0, 1]);
    for &b in &coop {
        sim.s.beds[b].grow_minutes = 600;
    }
    sim.work_coop_greenhouse(keeper, room);
    sim.work_coop_greenhouse(keeper, room);
    assert!(coop.iter().all(|&b| sim.s.beds[b].sown));
    sim.s.power.set_test_fuel(9);
    sim
}

fn greenhouse_outage_cut(mut sim: Sim, bench: &str) -> (usize, Vec<u64>) {
    let keeper = sim.s.beds[0].keeper;
    let room = sim.s.beds[0].room;
    while sim.s.clock.now < 1170 {
        sim.advance(sim.s.clock.now + 15);
        if coop_beds(&sim)
            .into_iter()
            .any(|b| sim.s.beds[b].stage() == CropStage::Harvestable)
        {
            sim.work_coop_greenhouse(keeper, room);
        }
        if let Some(event) = sim.s.events.iter().find(|event| {
            event.system == "greenhouse"
                && event.kind == "harvested"
                && event.detail.contains(bench)
        }) {
            let Payload::Item { quantity, .. } = event.payload else {
                panic!("harvest must put goods in dispatch");
            };
            return (quantity, event.parents.clone());
        }
    }
    panic!("{bench} did not reach dispatch");
}

#[test]
fn greenhouse_short_outage_preserves_full_yield() {
    let mut sim = greenhouse_outage_setup(315);
    sim.advance(345);
    assert!(sim.s.beds[1].power_interrupted(&sim.s.power));
    sim.advance(360);
    assert!(!sim.s.beds[1].power_interrupted(&sim.s.power));
    assert_eq!(greenhouse_outage_cut(sim, "Mains basil bench").0, 4);
}

#[test]
fn greenhouse_long_outage_reduces_yield_and_links_to_power() {
    let mut sim = greenhouse_outage_setup(180);
    sim.advance(300);
    let outage = sim
        .s
        .events
        .iter()
        .find(|event| event.system == "power" && event.kind == "outage")
        .unwrap()
        .id;
    let (quantity, parents) = greenhouse_outage_cut(sim, "Mains basil bench");
    assert_eq!(quantity, 2);
    assert!(parents.contains(&outage));
}

#[test]
fn greenhouse_backed_and_unbacked_diverge_during_outage() {
    let mut sim = greenhouse_outage_setup(180);
    sim.advance(300);
    assert!(!sim.s.beds[0].power_interrupted(&sim.s.power));
    assert!(sim.s.beds[1].power_interrupted(&sim.s.power));
    assert!(sim.bed_grown(0) > sim.bed_grown(1));
    assert_eq!(greenhouse_outage_cut(sim, "Backed basil bench").0, 4);
}

#[test]
fn greenhouse_outage_resume_preserves_seed_crop_and_nutrient_lots() {
    let mut continuous = greenhouse_outage_setup(180);
    continuous.advance(300);
    let mut resumed = round_trip(&continuous);
    continuous.advance(3 * 1440);
    resumed.advance(3 * 1440);
    assert_eq!(continuous.s.beds, resumed.s.beds);
    assert_eq!(
        continuous.s.container_inventory,
        resumed.s.container_inventory
    );
}

#[test]
fn ordinary_home_gardens_use_household_stock_and_resume() {
    let mut sim = Sim::new(42, VILLAGE);
    let homes: Vec<_> = sim
        .s
        .beds
        .iter()
        .enumerate()
        .filter(|(_, bed)| bed.name == "windowsill salad bed")
        .map(|(index, bed)| (index, bed.room, bed.nutrient))
        .collect();
    assert!(homes.len() >= 2, "seed 42 needs two eligible households");
    let (index, home, nutrient) = homes[0];
    let mut control = Sim::new(42, VILLAGE);
    assert!(control.use_stores(home, nutrient, control.stores_of(home, nutrient)));
    assert_eq!(control.bed_act(index, home), None);
    assert_eq!(sim.bed_act(index, home), Some(BedAct::Sow));
    assert!(sim.s.assigned.is_empty());
    let mut control = Sim::new(42, VILLAGE);
    control.s.beds[index].seeds = 0;

    sim.advance(4 * 1440);
    for &(index, _, _) in homes.iter().take(2) {
        assert!(sim.s.beds[index].sown, "ordinary gardener did not sow");
    }
    let mut resumed = round_trip(&sim);
    assert_eq!(resumed.s.beds, sim.s.beds);
    let salad = sim.s.data.item_id("green-salad").unwrap();
    let mut cuts = BTreeMap::new();
    let mut bowls = BTreeMap::new();
    let mut suppers = BTreeMap::new();
    let mut seen = 0;
    for minute in (4 * 1440..=18 * 1440).step_by(60) {
        sim.advance(minute);
        resumed.advance(minute);
        // The cut, bowl and supper checks only depend on earlier events.
        let first_new = sim.s.events.partition_point(|e| e.id <= seen);
        for event in sim.s.events.range(first_new..) {
            if event.system == "greenhouse"
                && event.kind == "harvested"
                && matches!(
                    event.payload,
                    Payload::Item {
                        container: Some(_),
                        quantity: 1..,
                        ..
                    }
                )
            {
                cuts.entry(event.room).or_insert(event.id);
            }
            if cuts.get(&event.room).is_some_and(|cut| *cut < event.id)
                && chore_event(&sim, event, "toss-a-green-salad", ChoreStage::Done)
            {
                bowls.entry(event.room).or_insert(event.id);
            }
            if bowls.get(&event.room).is_some_and(|bowl| *bowl < event.id)
                && event.kind == "use"
                && matches!(event.payload, Payload::Item { item, used: true, .. } if item == salad)
            {
                suppers
                    .entry(event.room)
                    .or_insert((event.actor, event.time));
            }
        }
        seen = sim.s.stats.events;
    }
    assert_eq!(resumed.s.beds, sim.s.beds);
    assert_eq!(resumed.s.container_inventory, sim.s.container_inventory);
    let (_, supper_at) = suppers[&home];
    control.advance(supper_at);
    assert_eq!(control.s.beds[index].harvests, 0);
    assert_eq!(control.stores_of(home, salad), 0);
    assert!(!control.s.events.iter().any(|event| {
        event.room == home
            && event.kind == "use"
            && matches!(event.payload, Payload::Item { item, used: true, .. } if item == salad)
    }));
    for &(index, home, _) in homes.iter().take(2) {
        assert!(
            sim.s.beds[index].harvests > 0,
            "ordinary gardener did not cut"
        );
        let (actor, minute) = suppers[&home];
        eprintln!(
            "{} ate salad at {} at minute {minute}",
            sim.s.data.people[actor].name, sim.s.data.rooms[home].name
        );
    }
}

#[test]
fn keeper_chooses_to_tend_installed_bed() {
    let mut sim = Sim::hydroponic_home(42).expect("household with space and kelp");
    let keeper = sim.s.beds[0].keeper;
    let home = sim.s.beds[0].room;
    let nutrient = sim.s.beds[0].nutrient;
    let crop = sim.s.beds[0].crop;
    assert!(sim.s.assigned.is_empty());

    let mut trace = vec![];
    let sown = until(&mut sim, keeper, 48, &mut trace, |_, e| {
        e.system == "greenhouse" && e.kind == "sown"
    });
    assert_eq!(sim.bed_work_at(keeper, home), None, "freshly fed bed");
    // Cooking draws from the same kelp stock. Establish a fed arm with
    // enough for a second dose even if the household makes another pot.
    assert_eq!(sim.stow_stores(home, nutrient, 2), 0);
    let mut short = round_trip(&sim);
    assert!(short.use_stores(home, nutrient, short.stores_of(home, nutrient)));

    let feed = until(&mut sim, keeper, 48, &mut trace, |_, e| {
        e.system == "greenhouse" && e.kind == "fed"
    });
    assert_eq!(feed.room, home);
    let cut = until(&mut sim, keeper, 48, &mut trace, |_, e| {
        e.system == "greenhouse" && e.kind == "harvested"
    });
    assert!(
        cut.time <= 4 * 1440,
        "sown at {}, cut at {}",
        sown.time,
        cut.time
    );
    assert!(matches!(cut.payload, Payload::Item {
        item, quantity: 2, container, used: false
    } if item == crop && container == sim.larder(home)));
    // A cook can draw the greens from the larder in the harvest minute.
    let used: usize = sim
        .s
        .events
        .iter()
        .filter(|event| event.id > cut.id && event.room == home)
        .filter_map(|event| match event.payload {
            Payload::Chore {
                chore,
                stage: ChoreStage::Begun,
                ..
            } => Some(&sim.s.data.chores[chore].consumes),
            _ => None,
        })
        .flatten()
        .filter(|ingredient| ingredient.item_id == crop)
        .map(|ingredient| ingredient.count)
        .sum();
    assert_eq!(sim.stores_of(home, crop) + used, 2);
    short.advance(cut.time);
    assert_eq!(short.s.beds[0].harvests, 0, "missed feed delayed the cut");
    assert_ne!(short.s.beds[0].stage(), CropStage::Harvestable);
    assert!(sim.s.assigned.is_empty());
}
