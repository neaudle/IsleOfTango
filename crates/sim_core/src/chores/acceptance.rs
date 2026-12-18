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
