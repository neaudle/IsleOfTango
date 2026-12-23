mod audit;
mod chronicle;
mod follow;
mod logbook;
mod pastime_shadow;
mod social;
mod storage;
use audit::{Audit, audit_chunk};
use chronicle::{Chronicle, Request};
use sim_core::*;
use std::{error::Error, fs, io::IsTerminal, time::Instant};
type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Default)]
struct Output<'a> {
    quiet: bool,
    history: Option<&'a str>,
    retain: u64,
    brief: bool,
    report: bool,
    audit: bool,
    roads: bool,
    pastime_shadow: bool,
    chronicle: Request<'a>,
}

// Minutes are relative to the start of this run, including when resuming a save.
fn progress_line(previous: u64, now: u64, total: u64) -> Option<String> {
    let days = total.div_ceil(1440);
    if now == total {
        Some(format!("day {days}/{days}"))
    } else if now / 1440 > previous / 1440 {
        Some(format!("day {}/{days}", now / 1440))
    } else {
        None
    }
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
    let chunk = if output.audit || output.chronicle.wanted() || output.pastime_shadow {
        audit_chunk(n)
    } else if db.is_some() {
        720
    } else {
        1440
    };
    let mut tally = output.audit.then(|| Audit::new(&sim));
    let mut shadow = output.pastime_shadow.then(pastime_shadow::Report::default);
    let mut log = output
        .chronicle
        .wanted()
        .then(|| Chronicle::new(output.chronicle.clone()));
    let progress = !output.quiet && std::io::stderr().is_terminal();
    let t = Instant::now();
    while sim.state().clock.now < end {
        let last = sim.state().stats.events;
        let previous = sim.state().clock.now;
        let until = end.min(previous + chunk);
        if sim.parallel {
            pool.install(|| sim.advance(until))
        } else {
            sim.advance(until)
        }
        sim.check();
        if let Some(a) = tally.as_mut() {
            a.absorb(&sim, last)?
        }
        if let Some(report) = shadow.as_mut() {
            report.absorb(&sim, last)?;
        }
        if let Some(c) = log.as_mut() {
            c.absorb(&sim, last)?
        }
        if let Some(c) = db.as_mut() {
            let t = Instant::now();
            storage::flush(c, &sim, last, output.retain, output.brief)?;
            io += t.elapsed().as_secs_f64()
        }
        if progress && let Some(line) = progress_line(previous - start, until - start, end - start)
        {
            eprint!("\r{line}");
        }
    }
    if progress && end > start {
        eprintln!();
    }
    if let Some(a) = &tally {
        a.report(&sim, chunk)
    }
    if let Some(report) = shadow {
        report.summary();
    }
    if let Some(c) = &log {
        c.report(&sim)
    }
    if !output.quiet {
        let elapsed = t.elapsed().as_secs_f64().max(1e-9);
        let stats = &sim.state().stats;
        let bytes = serde_json::to_vec(&sim.save_view())?.len();
        // Simulation route work only: a cloned world (Preview, forks) counts
        // its own queries on a cold cache of its own.
        let routes = sim.state().data.route_stats();
        println!(
            "n={n} workers={workers} minutes={} elapsed={elapsed:.5}s sim_s/s={:.0} decisions/s={:.0} events/s={:.0} evaluate_ms={:.2} commit_ms={:.2} finish_ms={:.2} daily_ms={:.2} sqlite_ms={:.2} queue={} snapshot_bytes={bytes} batches={} wide_batches={} wide_share={:.2} largest_batch={} route_queries={} route_searches={} route_expanded={} route_invalidations={}",
            end - start,
            (end - start) as f64 * 60. / elapsed,
            (stats.decisions - before.decisions) as f64 / elapsed,
            (stats.events - before.events) as f64 / elapsed,
            sim.eval_ns as f64 / 1e6,
            sim.commit_ns as f64 / 1e6,
            sim.finish_ns as f64 / 1e6,
            sim.daily_ns as f64 / 1e6,
            io * 1000.,
            sim.state().clock.queue.len(),
            sim.batches.scored,
            sim.batches.wide,
            sim.batches.wide_residents as f64 / sim.batches.residents.max(1) as f64,
            sim.batches.largest,
            routes.queries,
            routes.searches,
            routes.expanded,
            routes.invalidations,
        );
    }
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
/// The worker counts a benchmark compares: one, two, four and the requested
/// cap, in ascending order and without repeats.
fn bench_workers(cap: usize) -> Vec<usize> {
    let mut counts = vec![1];
    for w in [2, 4, cap] {
        if w <= cap.max(1) && !counts.contains(&w) {
            counts.push(w);
        }
    }
    counts
}

/// What a benchmark run must agree on across worker counts: the saved world,
/// its event and decision totals and the newest event.
fn fingerprint(sim: &Sim) -> Result<(u64, u64, u64, u64)> {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    serde_json::to_vec(&sim.save_view())?.hash(&mut hasher);
    format!("{:?}", sim.state().events.back()).hash(&mut hasher);
    let stats = &sim.state().stats;
    Ok((
        hasher.finish(),
        stats.events,
        stats.decisions,
        sim.state().clock.now,
    ))
}

/// Worker threads when `--workers` is not given: the machine's cores, at
/// least 1 and at most 8. Results do not depend on the count.
fn default_workers() -> usize {
    std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .clamp(1, 8)
}

const HELP: &str = "\
sim_cli runs the island simulation and prints performance statistics.
Usage: cargo run -p sim_cli -- [options]

Simulation
  --seed N          Set the world seed (default 42).
  --days N          Run for N days (default 1, or 3 with --bench).
  --until WHEN      Stop at an absolute minute, or at D:HH:MM (day D at HH:MM,
                    as the chronicle prints it), instead of using --days.
  --workers N       Use N worker threads (default available cores, capped at 8).
  --scenario NAME   Use village for the fixture roster (default is the full island).
  --original        Start with 15 residents instead of the full island roster.
  --no-wastewater-fault  Suppress new wastewater faults for a matched control run.
  --quiet           Hide daily progress and the final timing line.
  --bench           Benchmark several populations with 1, 2, 4 and N workers.

  --bench-reverse   Run the benchmark worker counts in descending order.

Files (off by default)
  --load FILE       Resume a saved simulation.
  --save FILE       Write the final state to a new JSON file.
  --history FILE    Archive events in a fresh SQLite database.
  --retain N        Keep the last N event IDs in history (default 0 keeps all).
  --brief           Omit choice events from history.

Reports (off by default)
  --report          Show village statistics and resident details.
  --audit           Audit events during the run and print the results.
  --roads           List regional routes, grades and bridges.
  --chronicle       Print island history and daily and weekly summaries.
  --stories         Tell village stories from recorded events.
  --logbook         Show voyages and harbor news.
  --social          Show relationships, disputes and gossip.
  --pastime-shadow  Compare recorded pastime verdicts with the experimental neural scorer.
  --follow NAME     Narrate a resident's days or filter stories and ledgers.
                    Part of a name picks the first match and says which.
  --list-residents  Print each resident's index, name and home settlement, then exit.
                    The index is what sim_doctor --resident and the preview's
                    --capture-resident take.
  --search TEXT     Find matching events.
  --trace ID        Trace an event through its causes.
  --limit N         Limit results (default 30, or 5 with --logbook).
  --help, -h        Show this help and exit.
";

struct Args<'a> {
    seed: u64,
    days: u64,
    until: Option<u64>,
    workers: usize,
    bench: bool,
    bench_reverse: bool,
    people: usize,
    no_wastewater_fault: bool,
    list_residents: bool,
    load: Option<&'a str>,
    save: Option<&'a str>,
    output: Output<'a>,
}

// Read --until as an absolute minute or as D:HH:MM, the chronicle's "day D HH:MM".
fn parse_until(text: &str) -> std::result::Result<u64, String> {
    if !text.contains(':') {
        return text
            .parse::<u64>()
            .map_err(|_| format!("--until needs a number, not {text:?}"));
    }
    let bad = |why: &str| format!("--until needs a minute or D:HH:MM, not {text:?} ({why})");
    let parts: Vec<_> = text.split(':').collect();
    let [day, hour, minute] = parts[..] else {
        return Err(bad("expected day, hours and minutes"));
    };
    let part = |p: &str| {
        p.parse::<u64>()
            .ok()
            .filter(|_| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
    };
    let (Some(day), Some(hour), Some(minute)) = (part(day), part(hour), part(minute)) else {
        return Err(bad("each part must be a number"));
    };
    if hour >= 24 {
        return Err(bad("hours must be under 24"));
    }
    if minute >= 60 {
        return Err(bad("minutes must be under 60"));
    }
    day.checked_mul(1440)
        .and_then(|m| m.checked_add(hour * 60 + minute))
        .ok_or_else(|| bad("too far ahead"))
}

// None requests help. Resolve resident names only after creating or loading the world.
fn parse_args(args: &[String]) -> Result<Option<Args<'_>>> {
    let has = |flag: &str| args.iter().any(|arg| arg == flag);
    if has("--help") || has("-h") {
        return Ok(None);
    }
    let mut values = std::collections::HashMap::new();
    let mut numbers = std::collections::HashMap::new();
    let mut iter = args.iter().map(String::as_str);
    while let Some(flag) = iter.next() {
        let mut value = || {
            iter.next()
                .filter(|v| !v.starts_with("--"))
                .ok_or_else(|| format!("{flag} needs a value"))
        };
        // Keep the first value for repeated options, as before.
        match flag {
            "--until" => {
                let text = value()?;
                numbers.entry(flag).or_insert(parse_until(text)?);
            }
            "--seed" | "--days" | "--workers" | "--retain" | "--trace" | "--limit" => {
                let text = value()?;
                let n = text
                    .parse::<u64>()
                    .map_err(|_| format!("{flag} needs a number, not {text:?}"))?;
                numbers.entry(flag).or_insert(n);
            }
            "--scenario" | "--load" | "--save" | "--history" | "--follow" | "--search" => {
                values.entry(flag).or_insert(value()?);
            }
            "--quiet"
            | "--bench"
            | "--bench-reverse"
            | "--original"
            | "--brief"
            | "--report"
            | "--audit"
            | "--roads"
            | "--chronicle"
            | "--stories"
            | "--logbook"
            | "--social"
            | "--list-residents"
            | "--pastime-shadow"
            | "--no-wastewater-fault" => {}
            _ => return Err(format!("unknown flag {flag} (try --help)").into()),
        }
    }
    let val = |flag: &str| values.get(flag).copied();
    let num = |flag: &str| numbers.get(flag).copied();
    if let Some(name) = val("--scenario")
        && name != "village"
    {
        return Err(format!("unknown scenario {name:?} for --scenario").into());
    }
    let workers = num("--workers").map_or_else(default_workers, |n| n as usize);
    if workers == 0 {
        return Err("--workers must be positive".into());
    }
    let bench = has("--bench") || has("--bench-reverse");
    let logbook = has("--logbook");
    Ok(Some(Args {
        seed: num("--seed").unwrap_or(42),
        days: num("--days").unwrap_or(if bench { 3 } else { 1 }),
        until: num("--until"),
        workers,
        bench,
        bench_reverse: has("--bench-reverse"),
        people: if has("--original") {
            15
        } else if val("--scenario") == Some("village") {
            VILLAGE
        } else {
            ISLAND
        },
        no_wastewater_fault: has("--no-wastewater-fault"),
        list_residents: has("--list-residents"),
        load: val("--load"),
        save: val("--save"),
        output: Output {
            quiet: has("--quiet"),
            history: val("--history"),
            retain: num("--retain").unwrap_or(0),
            brief: has("--brief"),
            report: has("--report"),
            audit: has("--audit"),
            roads: has("--roads"),
            pastime_shadow: has("--pastime-shadow"),
            chronicle: Request {
                summary: has("--chronicle"),
                stories: has("--stories"),
                narrate: false,
                logbook,
                social: has("--social"),
                follow: val("--follow"),
                search: val("--search"),
                trace: num("--trace"),
                limit: num("--limit").unwrap_or(if logbook { 5 } else { 30 }) as usize,
            },
        },
    }))
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let Args {
        seed,
        days,
        until,
        workers,
        bench,
        bench_reverse,
        people,
        no_wastewater_fault,
        list_residents,
        load,
        save,
        mut output,
    } = match parse_args(&args) {
        Ok(Some(options)) => options,
        Ok(None) => {
            print!("{HELP}");
            return Ok(());
        }
        Err(error) => {
            eprintln!("sim_cli: {error}");
            std::process::exit(2);
        }
    };
    if let Some(path) = save
        && !list_residents
    {
        storage::check_save_path(path)?;
    }
    if bench && !list_residents {
        let mut counts = bench_workers(workers);
        if bench_reverse {
            counts.reverse();
        }
        for n in [15, VILLAGE, 100, ISLAND, 500, 1000] {
            let mut results = Vec::with_capacity(counts.len());
            for &w in &counts {
                let mut sim = Sim::new(seed, n);
                if no_wastewater_fault {
                    sim.suppress_wastewater_faults();
                }
                let sim = run(
                    sim,
                    days * 1440,
                    w,
                    Output {
                        quiet: output.quiet,
                        ..Output::default()
                    },
                )?;
                results.push((w, fingerprint(&sim)?));
            }
            let (_, expected) = results.iter().find(|(w, _)| *w == 1).unwrap();
            for (w, result) in &results {
                if result != expected {
                    return Err(format!(
                        "n={n}: {w} workers diverged from 1 worker ({result:?} vs {expected:?})"
                    )
                    .into());
                }
            }
        }
        return Ok(());
    }
    let mut sim = if let Some(path) = load {
        storage::load_file(path)?
    } else {
        Sim::new(seed, people)
    };
    if no_wastewater_fault {
        sim.suppress_wastewater_faults();
    }
    if list_residents {
        print!("{}", follow::list(&sim));
        return Ok(());
    }
    let request = &mut output.chronicle;
    if let Some(name) = request.follow {
        // Name a part-match or a miss, so the reader knows what is followed.
        let filter = if request.logbook && !request.stories {
            "logbook filter"
        } else {
            "stories filter"
        };
        if let Some(line) = follow::note_for(&sim, name, filter) {
            eprintln!("sim_cli: {line}");
        }
    }
    if let Some(name) = request.follow
        && !request.stories
        && !request.logbook
    {
        request.narrate = !request.social && narrative::resident(&sim, name).is_some();
        request.stories = !request.narrate;
    }
    let end = until.unwrap_or_else(|| sim.state().clock.now + days * 1440);
    let sim = run(sim, end, workers, output)?;
    if let Some(path) = save {
        use std::io::Write;
        let bytes = serde_json::to_vec(&sim.save_view())?;
        // Another writer may have created the file since the initial check.
        fs::File::create_new(path)
            .and_then(|mut file| file.write_all(&bytes))
            .map_err(|error| format!("cannot save to {path}: {error}"))?;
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

#[cfg(test)]
mod cli_args {
    use super::*;

    #[test]
    fn bench_compares_one_two_four_and_the_cap() {
        assert_eq!(bench_workers(1), vec![1]);
        assert_eq!(bench_workers(2), vec![1, 2]);
        assert_eq!(bench_workers(3), vec![1, 2, 3]);
        assert_eq!(bench_workers(4), vec![1, 2, 4]);
        assert_eq!(bench_workers(8), vec![1, 2, 4, 8]);
    }

    #[test]
    fn progress_line_updates_once_per_day() {
        assert_eq!(progress_line(0, 360, 43200), None);
        assert_eq!(
            progress_line(16920, 17280, 43200).as_deref(),
            Some("day 12/30")
        );
        assert_eq!(progress_line(17280, 17640, 43200), None);
        assert_eq!(
            progress_line(42840, 43200, 43200).as_deref(),
            Some("day 30/30")
        );
    }

    #[test]
    fn progress_line_counts_a_partial_final_day() {
        assert_eq!(progress_line(0, 1440, 1500).as_deref(), Some("day 1/2"));
        assert_eq!(progress_line(1440, 1500, 1500).as_deref(), Some("day 2/2"));
    }

    fn error(args: &[&str]) -> String {
        let args: Vec<_> = args.iter().map(|s| s.to_string()).collect();
        parse_args(&args)
            .err()
            .expect("expected usage error")
            .to_string()
    }

    #[test]
    fn help() {
        for flag in ["--help", "-h"] {
            assert!(parse_args(&[flag.into()]).unwrap().is_none());
        }
    }

    #[test]
    fn unknown_flag() {
        assert!(error(&["--stores"]).contains("unknown flag --stores"));
    }

    #[test]
    fn missing_value() {
        for flag in ["--days", "--save", "--follow"] {
            assert_eq!(error(&[flag]), format!("{flag} needs a value"));
        }
        assert_eq!(error(&["--load", "--stories"]), "--load needs a value");
    }

    #[test]
    fn bad_number() {
        for flag in [
            "--seed",
            "--days",
            "--until",
            "--workers",
            "--retain",
            "--trace",
            "--limit",
        ] {
            assert_eq!(
                error(&[flag, "soon"]),
                format!("{flag} needs a number, not \"soon\"")
            );
        }
    }

    fn until(text: &str) -> Option<u64> {
        parse_args(&["--until".into(), text.into()])
            .unwrap()
            .unwrap()
            .until
    }

    #[test]
    fn until_clock_matches_the_absolute_minute() {
        assert_eq!(until("3:12:20"), Some(5060));
        assert_eq!(until("5060"), Some(5060));
        assert_eq!(until("0:00:00"), Some(0));
        assert_eq!(until("1:23:59"), Some(1440 + 23 * 60 + 59));
    }

    #[test]
    fn until_clock_rejects_bad_forms() {
        for text in [
            "3:25:00",
            "3:12",
            "3:12:60",
            "3::20",
            "3:12:20:1",
            "x:12:20",
            ":12:20",
        ] {
            let message = error(&["--until", text]);
            assert!(message.starts_with("--until "), "{text}: {message}");
            assert!(message.contains(text), "{text}: {message}");
        }
        assert!(error(&["--until", "3:25:00"]).contains("hours must be under 24"));
        assert!(error(&["--until", "3:12:60"]).contains("minutes must be under 60"));
        assert!(error(&["--until", "3:12"]).contains("expected day, hours and minutes"));
    }

    #[test]
    fn fresh_runs_select_the_island_or_an_explicit_fixture() {
        for (flags, people) in [
            (&[][..], ISLAND),
            (&["--scenario", "village"][..], VILLAGE),
            (&["--original"][..], 15),
            (&["--scenario", "village", "--original"][..], 15),
        ] {
            let args = flags
                .iter()
                .map(|flag| flag.to_string())
                .collect::<Vec<_>>();
            assert_eq!(parse_args(&args).unwrap().unwrap().people, people);
        }
    }

    #[test]
    fn defaults_depend_on_mode() {
        for (flags, days, limit) in [
            (vec![], 1, 30),
            (vec!["--bench".into()], 3, 30),
            (vec!["--logbook".into()], 1, 5),
        ] {
            let args = parse_args(&flags).unwrap().unwrap();
            assert_eq!(
                (args.seed, args.days, args.output.chronicle.limit),
                (42, days, limit)
            );
        }
    }
}
