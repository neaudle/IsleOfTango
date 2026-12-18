use sim_core::*;
use std::collections::BTreeMap;

/// What the people of the outlying stations do. Usage: stations [seed] [days]
fn main() {
    let mut a = std::env::args().skip(1);
    let seed: u64 = a.next().map_or(42, |v| v.parse().unwrap());
    let days: u64 = a.next().map_or(30, |v| v.parse().unwrap());
    let mut sim = Sim::new(seed, VILLAGE);
    let towns = sim.state().data.settlements.len();
    println!("settlements: {towns}");
    for (k, r) in sim.state().data.rooms.iter().enumerate() {
        if matches!(r.portal, Portal::Trail) && r.key.starts_with("light") {
            println!(
                "{} trail points {} from {}",
                r.key,
                r.trail.len(),
                sim.state().data.rooms[r.parent].key
            );
            let mut m = 0.;
            for w in r.trail.windows(2) {
                m += ((w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).abs();
            }
            println!("  length {m:.0} m  room {k}");
        }
    }
    let mut at: BTreeMap<(usize, String), u64> = BTreeMap::new();
    let mut away: BTreeMap<(usize, usize), u64> = BTreeMap::new();
    let mut failures: BTreeMap<String, u64> = BTreeMap::new();
    let mut last = 0u64;
    for t in (0..days * 1440).step_by(30) {
        sim.advance(t + 30);
        for e in sim.state().events.iter().filter(|e| e.id > last) {
            if e.kind == "failed" {
                *failures.entry(e.detail.clone()).or_default() += 1;
            }
        }
        last = sim.state().stats.events;
        for i in 0..VILLAGE {
            let ag = sim.get(i);
            let d = &sim.state().data;
            if i < 74 {
                let town = d.district(ag.room);
                if town >= 2 {
                    *away.entry((i, town)).or_default() += 30;
                }
                continue;
            }
            *at.entry((
                sim.state().data.district(ag.room),
                d.rooms[ag.room].key.clone(),
            ))
            .or_default() += 30;
        }
    }
    sim.check();
    let d = &sim.state().data;
    for ((town, room), m) in &at {
        println!(
            "{:>10} {:<22} {:>6} resident-hours",
            d.settlements[*town].key,
            room,
            m / 60
        );
    }
    let mut by_town = [0u64; 8];
    let mut people = [0usize; 8];
    for ((_, town), m) in &away {
        by_town[*town] += m;
        people[*town] += 1;
    }
    for t in 2..4 {
        println!(
            "original residents in {}: {} of them, {} hours",
            d.settlements[t].key,
            people[t],
            by_town[t] / 60
        );
    }
    println!("failures:");
    for (k, v) in failures.iter().filter(|(_, v)| **v > 20) {
        println!("  {v:>6} {k}");
    }
    let old: Vec<u64> = (0..74)
        .filter(|&i| d.people[i].machine.is_none())
        .map(|i| sim.get(i).hungry)
        .collect();
    println!(
        "original residents: hungry checks total {} worst {}",
        old.iter().sum::<u64>(),
        old.iter().max().unwrap()
    );
    let new: Vec<u64> = (74..VILLAGE).map(|i| sim.get(i).hungry).collect();
    println!(
        "new residents: hungry checks total {} worst {}",
        new.iter().sum::<u64>(),
        new.iter().max().unwrap()
    );
    for i in 74..VILLAGE {
        let ag = sim.get(i);
        let eats = ag.counts.get(&Act::Eat).copied().unwrap_or(0);
        println!(
            "{:<16} hunger {:>4} hungry_checks {:>3} eats {:>4} work {:>4} sleep {:>3}",
            d.people[i].name,
            ag.hunger,
            ag.hungry,
            eats,
            ag.counts.get(&Act::Work).copied().unwrap_or(0),
            ag.counts.get(&Act::Sleep).copied().unwrap_or(0)
        );
    }
}
