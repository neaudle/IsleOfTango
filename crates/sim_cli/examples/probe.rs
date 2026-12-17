use sim_core::*;
use std::collections::BTreeMap;

/// Daily behavioural probe. Usage: cargo run -p sim_cli --example probe -- [seed] [days]
/// Prints, per settlement and day: population, peak and mean hunger, cumulative unfulfilled
/// hunger checks, meal failures, service stock, and the island material balance.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let parse = |a: Option<String>, default: u64| -> Result<u64, Box<dyn std::error::Error>> {
        Ok(match a {
            Some(text) => text.parse()?,
            None => default,
        })
    };
    let seed = parse(args.next(), 42)?;
    let days = parse(args.next(), 30)?;
    let mut sim = Sim::new(seed, VILLAGE);
    let towns = sim.state().data.settlements.len();
    let services: Vec<Vec<usize>> = (0..towns)
        .map(|j| {
            sim.state()
                .data
                .objects
                .iter()
                .enumerate()
                .filter(|(_, o)| sim.state().data.district(o.room) == j)
                .map(|(k, _)| k)
                .collect()
        })
        .collect();
    let mut peak = vec![0i32; towns];
    let mut checks = vec![0u64; towns];
    let mut meals = vec![0u64; towns];
    let mut failures: BTreeMap<String, u64> = BTreeMap::new();
    let mut last_id = 0u64;
    for day in 1..=days {
        let mut min_stock = vec![usize::MAX; sim.state().stock.len()];
        for _ in 0..6 {
            let now = sim.state().clock.now;
            sim.advance(now + 240);
            sim.check();
            for (k, meals) in sim.state().stock.iter().enumerate() {
                min_stock[k] = min_stock[k].min(*meals);
            }
            for e in sim.state().events.iter().filter(|e| e.id > last_id) {
                if e.kind == "failed" {
                    *failures.entry(e.detail.clone()).or_default() += 1;
                }
            }
            last_id = sim.state().stats.events;
        }
        print!("day {day:>3}");
        for (j, t) in sim.state().data.settlements.iter().enumerate() {
            let local: Vec<_> = sim
                .state()
                .data
                .people
                .iter()
                .filter(|p| p.machine.is_none() && sim.state().data.district(p.home) == j)
                .collect();
            let hunger: Vec<i32> = local.iter().map(|p| sim.get(p.id).hunger).collect();
            let top = *hunger.iter().max().unwrap_or(&0);
            let mean = hunger.iter().sum::<i32>() / local.len().max(1) as i32;
            let checks_today = local.iter().map(|p| sim.get(p.id).hungry).sum::<u64>();
            peak[j] = peak[j].max(top);
            checks[j] += checks_today;
            meals[j] += local
                .iter()
                .map(|p| sim.get(p.id).counts[&Act::Eat] as u64)
                .sum::<u64>();
            let stock: Vec<(&str, usize)> = services[j]
                .iter()
                .map(|&k| (sim.state().data.objects[k].name.as_str(), min_stock[k]))
                .collect();
            println!(
                "\n  {:<13} n={} peak={:>4} mean={:>4} checks={:>4} cumulative_meals={} min_stock={:?}",
                t.name,
                local.len(),
                top,
                mean,
                checks[j],
                meals[j],
                stock
            );
        }
        let store: Vec<(&str, usize, usize)> = sim
            .state()
            .data
            .resources
            .iter()
            .enumerate()
            .map(|(j, r)| {
                (
                    r.name.as_str(),
                    sim.state().resources[j].stored,
                    sim.state().resources[j].source,
                )
            })
            .collect();
        println!(
            "  store/remaining {store:?} failures={failures:?} crossings={}",
            sim.state().stats.crossings
        );
    }
    println!("peak hunger {peak:?} checks {checks:?}");
    Ok(())
}
