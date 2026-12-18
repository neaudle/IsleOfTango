use sim_core::*;
use std::io::Write;

/// Shortage tracer. Usage: cargo run -p sim_cli --release --example shortage -- [seed] [days] [out]
///
/// Follows meal-counter shortages from harvest delivery through the daily stock, the meal
/// choices it changes, and the next-morning recovery. Writes a per-day per-service table to
/// `out` so the bulky log stays out of the terminal.
#[derive(Clone, Default)]
struct Day {
    min_stock: usize,
    harvest_kg: usize,
    harvests: usize,
    meals: usize,
    starved: usize,
    peak_hunger: i32,
    hungry_people: usize,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let parse = |a: Option<String>, default: u64| -> Result<u64, Box<dyn std::error::Error>> {
        Ok(match a {
            Some(text) => text.parse()?,
            None => default,
        })
    };
    let seed: u64 = parse(args.next(), 42)?;
    let days: u64 = parse(args.next(), 30)?;
    let out = args
        .next()
        .unwrap_or_else(|| "shortage-trace.txt".into());

    let mut sim = Sim::new(seed, VILLAGE);
    let towns = sim.s.data.settlements.len();
    // Meal counters, per settlement. Counters are the objects that author a meal list.
    let meals: Vec<bool> = sim.s.data.objects.iter().map(|o| !o.meals.is_empty()).collect();
    let keys: Vec<String> = sim.s.data.objects.iter().map(|o| o.key.clone()).collect();
    let supply: Vec<usize> = sim.s.data.objects.iter().map(|o| o.supply).collect();
    let rooms: Vec<usize> = sim.s.data.objects.iter().map(|o| o.room).collect();
    let services: Vec<Vec<usize>> = (0..towns)
        .map(|j| {
            (0..keys.len())
                .filter(|&k| meals[k] && sim.s.data.district(rooms[k]) == j)
                .collect()
        })
        .collect();
    let residents: Vec<usize> = (0..towns)
        .map(|j| {
            sim.s
                .data
                .people
                .iter()
                .filter(|p| p.machine.is_none() && sim.s.data.district(p.home) == j)
                .count()
        })
        .collect();
    let town_of: Vec<usize> = (0..keys.len()).map(|k| sim.s.data.district(rooms[k])).collect();
    // Room -> meal counter, built through the public content view.
    let mut counter_of_room: Vec<Option<usize>> = vec![None; sim.s.data.rooms.len()];
    for (k, room) in rooms.iter().enumerate() {
        if meals[k] {
            counter_of_room[*room] = Some(k);
        }
    }

    let mut days_log: Vec<Vec<Day>> = vec![];
    let mut current: Vec<Day> = vec![Default::default(); keys.len()];
    current.iter_mut().for_each(|d| d.min_stock = usize::MAX);
    let mut last_id = 0u64;
    let mut day = 0u64;

    while sim.s.clock.now < days * 1440 {
        let midnight = sim.s.clock.now / 1440 * 1440 + 1440;
        while sim.s.clock.now < midnight {
            sim.advance((sim.s.clock.now + 20).min(midnight));
            sim.check();
            for (k, stock) in sim.s.stock.iter().enumerate() {
                if meals.get(k).is_some_and(|m| *m) {
                    current[k].min_stock = current[k].min_stock.min(*stock);
                }
            }
            for e in sim.s.events.iter().filter(|e| e.id > last_id) {
                match (&e.payload, e.kind.as_str()) {
                    (Payload::Harvest { kg, destination, .. }, "harvest") => {
                        if let Some(k) = destination.and_then(|r| meal_counter(&counter_of_room, r)) {
                            current[k].harvest_kg += *kg;
                            current[k].harvests += 1;
                        }
                    }
                    (Payload::Activity { act: Act::Eat, object: Some(k) }, "complete") => {
                        current[*k].meals += 1;
                    }
                    (_, "failed") if e.detail == "no seat or meal" => {
                        if let Some(k) = meal_counter(&counter_of_room, e.room) {
                            current[k].starved += 1;
                        }
                    }
                    _ => {}
                }
            }
            last_id = sim.s.stats.events;
            for (j, local) in services.iter().enumerate() {
                let mut peak = 0i32;
                let mut hungry = 0usize;
                for p in sim
                    .s
                    .data
                    .people
                    .iter()
                    .filter(|p| p.machine.is_none() && sim.s.data.district(p.home) == j)
                {
                    let h = sim.get(p.id).hunger;
                    peak = peak.max(h);
                    hungry += (h > 430) as usize;
                }
                for k in local {
                    current[*k].peak_hunger = current[*k].peak_hunger.max(peak);
                    current[*k].hungry_people = current[*k].hungry_people.max(hungry);
                }
            }
        }
        if sim.s.day != day {
            day = sim.s.day;
            days_log.push(std::mem::take(&mut current));
            current = vec![Default::default(); keys.len()];
            current.iter_mut().for_each(|d| d.min_stock = usize::MAX);
        }
    }


    let mut report = String::new();
    for (d, log) in days_log.iter().enumerate() {
        for (k, row) in log.iter().enumerate() {
            if !meals[k] {
                continue;
            }
            report.push_str(&format!(
                "day {:>3} {:<12} town={:<11} daily_supply={:<4} harvested={:>4} kg in {:>3} loads  min_stock={:>4} meals={:>3} no_seat_or_meal={:>3} peak_hunger={:>4} hungry={:>2}\n",
                d,
                keys[k],
                sim.s.data.settlements[town_of[k]].name,
                supply[k] * residents[town_of[k]],
                row.harvest_kg,
                row.harvests,
                row.min_stock,
                row.meals,
                row.starved,
                row.peak_hunger,
                row.hungry_people
            ));
        }
    }
    let mut file = std::fs::File::create(&out)?;
    file.write_all(report.as_bytes())?;
    println!("seed {seed} days {days}: per-day service table written to {out}");
    for (d, log) in days_log.iter().enumerate() {
        for (k, row) in log.iter().enumerate() {
            if meals[k] && row.starved > 0 {
                println!(
                    "  day {d} {}: {} no_seat_or_meal, min_stock {}, harvested {} kg, peak_hunger {}",
                    keys[k], row.starved, row.min_stock, row.harvest_kg, row.peak_hunger
                );
            }
        }
    }
    Ok(())
}

/// The meal counter in this room, if the room hosts one.
fn meal_counter(counter_of_room: &[Option<usize>], room: usize) -> Option<usize> {
    counter_of_room[room]
}

