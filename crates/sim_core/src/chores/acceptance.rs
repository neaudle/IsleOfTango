use super::*;
use std::collections::BTreeMap;

/// A village lived for weeks with nothing scripted: the physical life of
/// the households shows in what the kernel itself wrote.
#[test]
fn a_village_lives_on_its_objects() {
    let days = 30;
    let mut sim = Sim::new(42, VILLAGE);
    let mut kinds: BTreeMap<(String, String), u64> = BTreeMap::new();
    let mut stages: BTreeMap<String, u64> = BTreeMap::new();
    let mut mid = None;
    while sim.s.clock.now < days * 1440 {
        let last = sim.s.stats.events;
        let next = sim.s.clock.queue.first().unwrap().0;
        sim.advance(next.min(days * 1440));
        for e in sim.s.events.iter().rev().take_while(|e| e.id > last) {
            *kinds.entry((e.system.clone(), e.kind.clone())).or_default() += 1;
            if let Payload::Chore { stage, chore, .. } = &e.payload {
                *stages
                    .entry(format!("{}:{stage:?}", sim.s.data.chores[*chore].key))
                    .or_default() += 1;
            }
        }
        if mid.is_none() && sim.s.clock.now >= 10 * 1440 {
            mid = Some((sim.snapshot(), sim.s.clock.now));
        }
    }
    sim.check();
    let count = |system: &str, kind: &str| {
        kinds
            .get(&(system.to_string(), kind.to_string()))
            .copied()
            .unwrap_or(0)
    };
    let done = |chore: &str| stages.get(&format!("{chore}:Done")).copied().unwrap_or(0);
    // 1. Ingredients, then a meal, then eating it.
    assert!(count("objects", "made") > 0, "{kinds:?}");
    assert!(
        done("cook-fish-porridge") + done("cook-kelp-pottage") + done("cook-berry-flatbread") > 0
    );
    assert!(sim.s.stats.home_meals > 0);
    // 2. A tool borrowed from a neighbour, used, and returned.
    assert!(count("objects", "lend") > 0 && count("objects", "return") > 0);
    // 3. Missing equipment is asked for, or bought.
    assert!(sim.s.stats.bought > 0);
    // 4. The shared larders and cupboards hold what they should, once.
    // (check() validated every container and object above.)
    // 5. A workplace transforms or consumes physical resources.
    assert!(sim.s.stats.crafted > 0);
    // 6. Transport of resources between rooms.
    assert!(count("objects", "place") > 0 && count("objects", "take") > 0);
    // 7. Wear shows: some tool was spent or mended.
    assert!(sim.s.stats.mended > 0 || count("objects", "broke") > 0);
    // 8. Interrupted activities are broken off and resumed or let go.
    let resumed = stages
        .iter()
        .filter(|(k, _)| k.ends_with(":Resumed"))
        .count();
    assert!(
        resumed > 0 || sim.s.stats.chores_abandoned > 0,
        "{stages:?}"
    );
    // 9. Housework done together.
    assert!(sim.s.stats.chores_done > 100);
    // 10. A shortage changes behaviour: a resident went without and said so.
    assert!(stages.keys().any(|k| k.ends_with(":Failed")));
    // 11. Save and resume: the restored village lives the same days.
    let ((state, agents), at) = mid.unwrap();
    let mut restored = Sim::restore(state, agents).unwrap();
    restored.advance(days * 1440);
    let (a, _) = sim.snapshot();
    let (b, _) = restored.snapshot();
    assert_eq!(a.things.len(), b.things.len());
    assert_eq!(format!("{:?}", a.things), format!("{:?}", b.things));
    assert_eq!(format!("{:?}", a.upkeep), format!("{:?}", b.upkeep));
    assert_eq!(a.stats.chores_done, b.stats.chores_done, "from minute {at}");
}

#[test]
fn a_mended_coat_can_wear_out_and_be_replaced_from_stock() {
    let mut sim = Sim::new(42, ISLAND);
    let joy = sim
        .s
        .data
        .people
        .iter()
        .find(|p| p.name == "Joy Lim")
        .unwrap()
        .id;
    let home = sim.s.data.people[joy].home;
    let coat = sim.s.data.item_id(RAINCOAT).unwrap();
    let serial = sim
        .things_at(Place::Room(home))
        .into_iter()
        .find(|&t| {
            sim.thing_item(t) == Some(coat) && sim.thing(t).unwrap().owner == Owner::Person(joy)
        })
        .unwrap();
    let set_spent = |sim: &mut Sim| {
        sim.things
            .set::<things::Durability>(serial, |wear| wear.0 = 0)
    };
    set_spent(&mut sim);
    sim.mend_worn(joy);
    let patched = sim.thing(serial).unwrap();
    assert!(patched.garment_mended);
    assert!(!garment_worn(patched.left, sim.s.data.items[coat].uses));
    assert!(!sim.replacement_outerwear(joy, RAINCOAT));

    set_spent(&mut sim);
    assert_eq!(sim.garment_to_mend(joy), None);
    let room = sim
        .s
        .data
        .rooms
        .iter()
        .position(|room| room.key == "bay-market")
        .unwrap();
    let shelf = sim.shelf(room).unwrap();
    let stock = sim
        .things_at(Place::Stored(shelf))
        .into_iter()
        .find(|&t| sim.thing_item(t) == Some(coat))
        .unwrap();
    let shop = sim
        .s
        .data
        .chores
        .iter()
        .find(|chore| chore.kind == "shop")
        .unwrap()
        .clone();
    let price = sim.s.data.items[coat].price;
    crate::tests::relocate(&mut sim, joy, room);
    sim.s.clock.now = economy::BAY_MARKET_HOURS.start;
    sim.edit(joy).money = price;
    // Exact cash and a free hand make the coat the only purchase.
    for held in sim.carried_things(joy) {
        sim.set_place(held, Place::Room(home));
    }
    sim.shop(joy, &shop);
    assert_eq!(sim.get(joy).money, 0);
    let new = sim.thing(stock).unwrap();
    assert_eq!(new.owner, Owner::Person(joy));
    assert_eq!(new.place, Place::Carried(joy));
    assert!(!new.garment_mended);
    sim.hang_outerwear(joy, home);
    assert_eq!(sim.thing(stock).unwrap().place, Place::Room(home));
    assert_eq!(sim.thing(serial).unwrap().left, 0);
    assert!(!sim.replacement_outerwear(joy, RAINCOAT));
}
