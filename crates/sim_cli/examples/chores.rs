//! What residents do with objects and chores. Usage:
//! cargo run --release -p sim_cli --example chores -- [seed] [days] [residents]
//! Reads the event ring after every step (so nothing is evicted unseen) and
//! prints totals by kind, the household stores at the end and a sample of
//! plain-language lines. Read only.
use sim_core::*;
use std::collections::BTreeMap;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let seed: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(42);
    let days: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(14);
    let n: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(VILLAGE);
    let mut sim = Sim::new(seed, n);
    let mut counts: BTreeMap<String, u64> = BTreeMap::new();
    let mut sample: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut by_chore: BTreeMap<String, u64> = BTreeMap::new();
    let mut why_failed: BTreeMap<String, u64> = BTreeMap::new();
    let mut last = 0;
    while sim.state().clock.now < days * 1440 {
        let next = sim.state().clock.queue.first().map_or(1440, |x| x.0);
        sim.advance(next.min(days * 1440));
        let seen = last;
        for e in sim.state().events.iter().filter(|e| e.id > seen) {
            // CHORES_TRACE=<resident>,<from>,<to> prints that resident's events.
            if let Ok(t) = std::env::var("CHORES_TRACE") {
                let v: Vec<u64> = t.split(',').filter_map(|x| x.parse().ok()).collect();
                if v.len() == 3 && e.actor as u64 == v[0] && e.time >= v[1] && e.time <= v[2] {
                    println!(
                        "{} {}/{} room {} {}",
                        e.time, e.system, e.kind, e.room, e.detail
                    );
                }
            }
            if matches!(e.system.as_str(), "chore" | "objects" | "household")
                || (e.system == "items" && matches!(e.kind.as_str(), "bought" | "take" | "place"))
            {
                let key = format!("{}/{}", e.system, e.kind);
                *counts.entry(key.clone()).or_default() += 1;
                let list = sample.entry(key).or_default();
                if list.len() < 4 {
                    list.push(format!(
                        "day {} {:02}:{:02} {}",
                        e.time / 1440,
                        e.time % 1440 / 60,
                        e.time % 60,
                        e.detail
                    ));
                }
            }
            if let Payload::Chore { chore, stage, .. } = &e.payload {
                let name = &sim.state().data.chores[*chore].key;
                *by_chore.entry(format!("{name} {stage:?}")).or_default() += 1;
                if *stage == ChoreStage::Failed && e.detail.contains("hands full") {
                    let held: Vec<String> = sim
                        .carried_things(e.actor)
                        .into_iter()
                        .map(|t| {
                            let r = sim.thing(t).unwrap();
                            format!("{} ({:?}, loan {})", r.name, r.owner, r.loan.is_some())
                        })
                        .collect();
                    let l = sample.entry("hands-full".into()).or_default();
                    if l.len() < 8 {
                        l.push(format!("{} holding {}", e.detail, held.join("; ")));
                    }
                }
                if *stage == ChoreStage::Failed {
                    let why = e.detail.split(": ").last().unwrap_or("").to_string();
                    *why_failed.entry(why).or_default() += 1;
                }
            }
            last = last.max(e.id);
        }
    }
    let s = sim.state();
    println!("seed {seed}, {days} days, {n} residents");
    for (k, v) in &counts {
        println!("{k:>22} {v}");
    }
    for (k, v) in &by_chore {
        println!("  {k:>40} {v}");
    }
    for (k, v) in &why_failed {
        println!("  failed: {k:>40} {v}");
    }
    let st = &s.stats;
    println!(
        "chores done {} broken {} abandoned {} | home meals cooked {} | bought {} | lent {} returned {} overdue {} | mended {} | failed {}",
        st.chores_done,
        st.chores_broken,
        st.chores_abandoned,
        st.home_meals,
        st.bought,
        st.lent,
        st.returned,
        st.overdue,
        st.mended,
        st.failed
    );
    let hungry: u64 = (0..n).map(|i| sim.get(i).hungry).sum();
    let worst = (0..n).map(|i| sim.get(i).hungry).max().unwrap_or(0);
    println!("hungry checks {hungry}, worst {worst}");
    let (dirt, dishes): (i32, i32) = s
        .upkeep
        .values()
        .fold((0, 0), |a, u| (a.0 + u.dirt, a.1 + u.dishes));
    println!(
        "homes tracked {} total dirt {dirt} dishes {dishes}",
        s.upkeep.len()
    );
    let lying = s
        .things
        .iter()
        .filter(|t| matches!(t.place, Place::Room(_)) && t.item.is_some())
        .count();
    let lent = s.things.iter().filter(|t| t.loan.is_some()).count();
    println!(
        "objects {} (lying about {lying}, on loan {lent})",
        s.things.iter().filter(|t| t.item.is_some()).count()
    );
    for (k, list) in &sample {
        println!("-- {k}");
        for l in list {
            println!("   {l}");
        }
    }
}
