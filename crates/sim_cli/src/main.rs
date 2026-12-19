mod audit;
mod chronicle;
mod logbook;
mod social;
mod storage;
mod stories;
use audit::{Audit, audit_chunk};
use chronicle::{Chronicle, Request};
use sim_core::*;
use std::{error::Error, fs, time::Instant};
type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Default)]
struct Output<'a> {
    history: Option<&'a str>,
    retain: u64,
    brief: bool,
    report: bool,
    audit: bool,
    roads: bool,
    chronicle: Request<'a>,
}

fn run(mut sim: Sim, end: u64, workers: usize, output: Output<'_>) -> Result<Sim> {
    let mut db = output.history.map(storage::open_history).transpose()?;
    let start = sim.state().clock.now;
    if end < start {
        return Err("cannot reverse time".into());
    }
    let n = sim.state().data.people.len();
    let before = sim.state().stats.clone();
    sim.parallel = workers > 1;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .build()?;
    let mut io = 0.;
    // An audit reads every event, so its chunk has to fit the kernel event ring.
    let chunk = if output.audit || output.chronicle.wanted() {
        audit_chunk(n)
    } else if db.is_some() {
        720
    } else {
        1440
    };
    let mut tally = output.audit.then(|| Audit::new(&sim));
    let mut log = output
        .chronicle
        .wanted()
        .then(|| Chronicle::new(output.chronicle.clone()));
    let t = Instant::now();
    while sim.state().clock.now < end {
        let last = sim.state().stats.events;
        let until = end.min(sim.state().clock.now + chunk);
        if sim.parallel {
            pool.install(|| sim.advance(until))
        } else {
            sim.advance(until)
        }
        sim.check();
        if let Some(a) = tally.as_mut() {
            a.absorb(&sim, last)?
        }
        if let Some(c) = log.as_mut() {
            c.absorb(&sim, last)?
        }
        if let Some(c) = db.as_mut() {
            let t = Instant::now();
            storage::flush(c, &sim, last, output.retain, output.brief)?;
            io += t.elapsed().as_secs_f64()
        }
    }
    if let Some(a) = &tally {
        a.report(&sim, chunk)
    }
    if let Some(c) = &log {
        c.report(&sim)
    }
    let elapsed = t.elapsed().as_secs_f64().max(1e-9);
    let stats = &sim.state().stats;
    let bytes = serde_json::to_vec(&sim.save_view())?.len();
    println!(
        "n={n} workers={workers} minutes={} elapsed={elapsed:.5}s sim_s/s={:.0} decisions/s={:.0} events/s={:.0} evaluate_ms={:.2} commit_ms={:.2} finish_ms={:.2} daily_ms={:.2} sqlite_ms={:.2} queue={} snapshot_bytes={bytes}",
        end - start,
        (end - start) as f64 * 60. / elapsed,
        (stats.decisions - before.decisions) as f64 / elapsed,
        (stats.events - before.events) as f64 / elapsed,
        sim.eval_ns as f64 / 1e6,
        sim.commit_ns as f64 / 1e6,
        sim.finish_ns as f64 / 1e6,
        sim.daily_ns as f64 / 1e6,
        io * 1000.,
        sim.state().clock.queue.len()
    );
    if output.report {
        print_report(&sim);
    }
    if output.roads {
        print_roads(&sim);
    }
    Ok(sim)
}

/// The regional road network: what the relief allows, not what residents use yet.
fn print_roads(sim: &Sim) {
    let net = sim.roads();
    println!(
        "roads seed={} routes={} total={:.1} km bridges={}",
        sim.state().seed,
        net.routes.len(),
        net.total_km(),
        net.bridge_count()
    );
    for r in &net.routes {
        println!(
            "roads {:?} {} -> {} {:.1} km ascent {:.0} m steepest {:.0}% bridges {} ({:.0} m) walk {} min",
            r.class,
            r.from,
            r.to,
            r.length_m / 1000.,
            r.ascent_m,
            r.max_grade * 100.,
            r.bridges.len(),
            r.bridge_m,
            regional_minutes(r.length_m, r.ascent_m)
        );
    }
    for s in net.unreached() {
        println!(
            "roads cut off: {} (no passable grade from the network)",
            s.name
        );
    }
}

fn print_report(sim: &Sim) {
    let end = sim.state().clock.now;
    let stats = &sim.state().stats;
    println!(
        "{} / {} circa {} | seed {} | minute {end} | cumulative totals\n{stats:#?}",
        sim.state().data.settlements[0].name,
        sim.state().data.island,
        sim.state().data.year,
        sim.state().seed
    );
    let data = &sim.state().data;
    println!(
        "{} individually scheduled, {} background",
        data.people.len(),
        data.background_population()
    );
    for site in data.sites() {
        match site.id {
            SiteId::Settlement(_) => println!(
                "{} | {} rooms, {} residents",
                site.name, site.rooms, site.residents
            ),
            SiteId::Landmark(j) if site.resources > 0 => {
                let access = data
                    .town_sites()
                    .iter()
                    .enumerate()
                    .filter_map(|(k, t)| sim.foot_minutes(k, j).map(|m| (m, &t.name)))
                    .min()
                    .map_or_else(
                        || "no regional route".to_string(),
                        |(m, t)| format!("{m} min from {t}"),
                    );
                println!(
                    "{} | outpost, {} resources, {access}",
                    site.name, site.resources
                );
            }
            _ => {}
        }
    }
    for (j, r) in sim.state().data.resources.iter().enumerate() {
        println!(
            "{} / {} ({:?}): {} kg remaining, {} kg harvested",
            sim.state().data.landmarks[r.site].name,
            r.name,
            r.origin,
            sim.state().resources[j].source,
            stats.harvested[j]
        );
    }
    println!("Conditions {:?}", sim.weather());
    let mut hunger = 0;
    let mut positive = 0;
    let mut negative = 0;
    let mut memories = 0;
    for p in &sim.state().data.people {
        let a = sim.get(p.id);
        hunger += a.hungry;
        memories += a.memories.len();
        positive += a.bonds.values().filter(|b| b.trust > 0).count();
        negative += a.bonds.values().filter(|b| b.trust < 0).count();
        // What the resident has made of their hours: the trade they have
        // practised most, and the pastime they take up when the day is their
        // own. Both are only what the resident actually did, which is the
        // whole rule of it.
        let trade = a
            .practice
            .iter()
            .enumerate()
            .max_by_key(|(_, minutes)| **minutes)
            .filter(|(_, minutes)| **minutes > 0)
            .map_or("no trade yet".to_string(), |(family, minutes)| {
                format!("{} ({}m)", Domain::ALL[family].name(), minutes)
            });
        // An Icon is on the island's hours all day and has no evening of its
        // own, so it keeps no pastime: there is no hour it is free in.
        let pastime = match (p.machine.is_some(), a.hobby) {
            (true, _) => "no hours of its own".to_string(),
            (false, Some(k)) => sim.state().data.hobby(k).name.clone(),
            (false, None) => "nothing in particular".to_string(),
        };
        println!(
            "{:14} {:?} trade={trade} pastime={pastime} hungry_checks={}",
            p.name, a.counts, a.hungry
        )
    }
    println!(
        "unfulfilled hunger checks={hunger} positive ties={positive} negative ties={negative} memories={memories} recent events={} invariant violations=0 (fail-fast)",
        sim.state().events.len()
    );
}
/// Worker threads when `--workers` is not given: the machine's cores, at
/// least 1 and at most 8. Results do not depend on the count.
fn default_workers() -> usize {
    std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .clamp(1, 8)
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let has = |k: &str| args.iter().any(|a| a == k);
    let val = |k: &str| {
        args.iter()
            .position(|a| a == k)
            .map(|i| args.get(i + 1).expect("missing argument").as_str())
    };
    let num =
        |k: &str, d: u64| -> Result<u64> { Ok(val(k).map(str::parse).transpose()?.unwrap_or(d)) };
    if val("--scenario").unwrap_or("village") != "village" {
        return Err("unknown scenario".into());
    }
    let seed = num("--seed", 42)?;
    let days = num("--days", if has("--bench") { 3 } else { 1 })?;
    let workers = num("--workers", default_workers() as u64)? as usize;
    if workers == 0 {
        return Err("workers must be positive".into());
    }
    if has("--bench") {
        for n in [15, VILLAGE, 100, 500, 1000] {
            for w in [1, workers] {
                run(Sim::new(seed, n), days * 1440, w, Output::default())?;
            }
        }
        return Ok(());
    }
    let sim = if let Some(path) = val("--load") {
        storage::load(&fs::read(path)?)?
    } else {
        Sim::new(seed, if has("--original") { 15 } else { VILLAGE })
    };
    // A follow that names a resident tells their days; any other follow
    // filters the stories as before.
    let explicit = has("--stories") || has("--logbook") || has("--social");
    let narrate =
        !explicit && val("--follow").is_some_and(|n| narrative::resident(&sim, n).is_some());
    let end = num("--until", sim.state().clock.now + days * 1440)?;
    let sim = run(
        sim,
        end,
        workers,
        Output {
            history: val("--history"),
            retain: num("--retain", 0)?,
            brief: has("--brief"),
            report: has("--report"),
            audit: has("--audit"),
            roads: has("--roads"),
            chronicle: Request {
                summary: has("--chronicle"),
                stories: has("--stories")
                    || (!has("--logbook") && !narrate && val("--follow").is_some()),
                narrate,
                logbook: has("--logbook"),
                social: has("--social"),
                follow: val("--follow"),
                search: val("--search"),
                trace: val("--trace").map(str::parse).transpose()?,
                limit: num("--limit", if has("--logbook") { 5 } else { 30 })? as usize,
            },
        },
    )?;
    if let Some(path) = val("--save") {
        use std::io::Write;
        let bytes = serde_json::to_vec(&sim.save_view())?;
        fs::File::create_new(path)?.write_all(&bytes)?
    }
    Ok(())
}

#[cfg(test)]
mod default_workers_tests {
    use super::default_workers;

    #[test]
    fn default_workers_follows_available_cores_capped_at_eight() {
        let w = default_workers();
        assert!((1..=8).contains(&w), "default_workers()={w} outside 1..=8");
        if w > 1 {
            let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
            assert!(
                cores > 1,
                "default_workers()={w} but only {cores} core reported"
            );
        }
    }
}
