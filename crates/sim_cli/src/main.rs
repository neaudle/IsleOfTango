use rusqlite::{Connection, params};
use sim_core::*;
use std::{collections::BTreeMap, error::Error, fs, time::Instant};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn load(bytes: &[u8]) -> Result<Sim> {
    let mut snapshot: serde_json::Value = serde_json::from_slice(bytes)?;
    let state = &mut snapshot[0];
    match (state["version"].as_u64(), state["data"]["version"].as_u64()) {
        (Some(1), Some(1)) => migrate_v1(state)?,
        (Some(2), Some(2)) => {}
        _ => return Err("unsupported save".into()),
    }
    let (s, a): (State, Vec<Agent>) = serde_json::from_value(snapshot)?;
    Ok(Sim::restore(s, a)?)
}

// Preserve every ordinal in pending actions, beliefs, stock and event history.
// Never infer legacy references from the current scenario.
fn migrate_v1(state: &mut serde_json::Value) -> Result<()> {
    use serde_json::Value;
    let mut layout: Value = serde_json::from_str(include_str!("v1_layout.json"))?;
    let data = &mut state["data"];
    for (i, key) in ["settlement", "east"].iter().enumerate() {
        layout["settlements"][i]["name"] = data[*key].take();
    }
    data["settlements"] = layout["settlements"].take();
    let keys = layout["rooms"].as_array().unwrap();
    let rooms = data["rooms"].as_array_mut().ok_or("missing rooms")?;
    if rooms.len() != keys.len() {
        return Err("unknown v1 room layout".into());
    }
    for (r, key) in rooms.iter_mut().zip(keys) {
        r["key"] = key.clone();
        r["town"] = key.as_str().unwrap().split_once('-').unwrap().0.into();
    }
    let objects = data["objects"].as_array_mut().ok_or("missing counters")?;
    let legacy = layout["objects"].as_array().unwrap();
    if objects.len() != legacy.len() {
        return Err("unknown v1 counter layout".into());
    }
    for (o, metadata) in objects.iter_mut().zip(legacy) {
        let room = o["room"].as_u64().ok_or("missing counter location")? as usize;
        if keys.get(room) != Some(&metadata["location"]) {
            return Err("invalid v1 counter location".into());
        }
        o.as_object_mut()
            .unwrap()
            .extend(metadata.as_object().unwrap().clone());
    }
    data["version"] = 2.into();
    state["version"] = 2.into();
    Ok(())
}
// The kernel ring retains the last 4,096 events, so a consumer that reads every
// event has to advance in a chunk that stays inside that window at any roster size.
fn audit_chunk(people: usize) -> u64 {
    (720 * VILLAGE as u64 / people.max(1) as u64).clamp(1, 720)
}
fn pairs(counts: &BTreeMap<String, u64>) -> String {
    let text: Vec<_> = counts
        .iter()
        .map(|(name, count)| format!("{name}={count}"))
        .collect();
    if text.is_empty() {
        "-".into()
    } else {
        text.join(" ")
    }
}
/// Shortage and needs totals folded from the live event stream. Read only: the
/// kernel is never written to and the report is ordered and seed deterministic.
#[derive(Default, PartialEq)]
struct Audit {
    seen: u64,
    first: Minute,
    last: Minute,
    acts: BTreeMap<String, u64>,
    meals: BTreeMap<Id, u64>,
    meals_without_service: u64,
    failures: BTreeMap<String, u64>,
    signs: BTreeMap<String, u64>,
    deliveries: BTreeMap<String, u64>,
    shares: u64,
    stock: Vec<usize>,
    samples: u64,
}
impl Audit {
    /// Fold every event appended since the previous call.
    fn absorb(&mut self, sim: &Sim, prior: u64) -> Result<()> {
        let fresh = sim.s.stats.events - prior;
        if fresh > sim.s.events.len() as u64 {
            return Err("history buffer exceeded".into());
        }
        for e in sim.s.events.iter().rev().take(fresh as usize).rev() {
            if self.seen == 0 {
                self.first = e.time
            }
            self.last = e.time;
            match (e.system.as_str(), e.kind.as_str(), &e.payload) {
                ("activity", "complete", Payload::Activity { act, object }) => {
                    *self.acts.entry(e.detail.clone()).or_default() += 1;
                    if *act == Act::Eat {
                        if let Some(service) = object {
                            *self.meals.entry(*service).or_default() += 1;
                        } else {
                            self.meals_without_service += 1;
                        }
                    }
                }
                ("activity", "failed", _) => {
                    *self.failures.entry(e.detail.clone()).or_default() += 1
                }
                ("perception", "read sign", Payload::Service { closed, .. }) => {
                    *self.signs.entry(format!("closed={closed}")).or_default() += 1
                }
                (
                    "resources",
                    "harvest",
                    Payload::Harvest {
                        kg, destination, ..
                    },
                ) => {
                    // A zero-kg harvest records an attempted delivery to no room.
                    let room =
                        destination.map_or("-".into(), |room| sim.s.data.rooms[room].key.clone());
                    *self.deliveries.entry(room).or_default() += *kg as u64
                }
                ("social", "share", _) => self.shares += 1,
                _ => {}
            }
        }
        self.seen += fresh;
        if self.stock.len() == sim.s.stock.len() {
            for (j, meals) in sim.s.stock.iter().enumerate() {
                self.stock[j] = self.stock[j].min(*meals)
            }
        } else {
            self.stock = sim.s.stock.clone()
        }
        self.samples += 1;
        Ok(())
    }
    fn report(&self, sim: &Sim, chunk: u64) {
        println!(
            "audit seed={} minute={} people={} events={} folded={} window={}-{} chunk={}",
            sim.s.seed,
            sim.s.clock.now,
            sim.s.data.people.len(),
            sim.s.stats.events,
            self.seen,
            self.first,
            self.last,
            chunk
        );
        println!("audit activity {}", pairs(&self.acts));
        println!("audit failure {}", pairs(&self.failures));
        println!(
            "audit perception {} social_shares={}",
            pairs(&self.signs),
            self.shares
        );
        println!("audit delivery_kg {}", pairs(&self.deliveries));
        println!("audit meals_without_service={}", self.meals_without_service);
        for (j, o) in sim.s.data.objects.iter().enumerate() {
            println!(
                "audit service key={} settlement={} slots={} meals={} stock={} min_stock={} samples={}",
                o.key,
                sim.s.data.settlements[sim.s.data.district(o.room)].name,
                o.slots,
                self.meals.get(&j).copied().unwrap_or_default(),
                sim.s.stock[j],
                self.stock[j],
                self.samples
            );
        }
        for (j, r) in sim.s.data.resources.iter().enumerate() {
            println!(
                "audit resource name={} origin={:?} landmark={} kg={}/{} renew={} harvested={} store={}",
                r.name,
                r.origin,
                sim.s.data.landmarks[r.site].name,
                r.kg,
                r.limit,
                r.renew,
                sim.s.stats.harvested[j],
                sim.s.inventory.get(j).copied().unwrap_or_default()
            );
        }
        for (j, t) in sim.s.data.settlements.iter().enumerate() {
            let local: Vec<_> = sim
                .s
                .data
                .people
                .iter()
                .filter(|p| p.machine.is_none() && sim.s.data.district(p.home) == j)
                .collect();
            let range = |act: Act| {
                let counts: Vec<_> = local
                    .iter()
                    .map(|p| sim.get(p.id).counts.get(&act).copied().unwrap_or_default())
                    .collect();
                (
                    counts.iter().min().copied().unwrap_or_default(),
                    counts.iter().max().copied().unwrap_or_default(),
                )
            };
            let meals = range(Act::Eat);
            let sleeps = range(Act::Sleep);
            let work = range(Act::Work);
            println!(
                "audit needs settlement={} biological={} hungry_checks={} peak_hunger={} meals={}-{} sleeps={}-{} work={}-{}",
                t.name,
                local.len(),
                local.iter().map(|p| sim.get(p.id).hungry).sum::<u64>(),
                local
                    .iter()
                    .map(|p| sim.get(p.id).hunger)
                    .max()
                    .unwrap_or_default(),
                meals.0,
                meals.1,
                sleeps.0,
                sleeps.1,
                work.0,
                work.1
            );
        }
        println!(
            "audit crossings={} reroutes={} conditions={:?}",
            sim.s.stats.crossings,
            sim.s.stats.reroutes,
            sim.weather()
        );
    }
}
fn flush(db: &mut Connection, s: &Sim, last: u64, keep: u64, brief: bool) -> Result<()> {
    let tx = db.transaction()?;
    if s.s.stats.events - last > s.s.events.len() as u64 {
        return Err("history buffer exceeded".into());
    }
    {
        let mut stmt = tx.prepare_cached("INSERT INTO history VALUES(?,?,?,?,?,?,?,?)")?;
        for e in
            s.s.events
                .iter()
                .rev()
                .take((s.s.stats.events - last) as usize)
        {
            if brief && e.kind == "choose" {
                continue;
            }
            stmt.execute(params![
                i64::try_from(e.id)?,
                i64::try_from(e.time)?,
                e.actor as i64,
                e.room as i64,
                e.peer.map(|x| x as i64),
                e.kind,
                e.system,
                serde_json::to_string(e)?
            ])?;
        }
    }
    if keep > 0 {
        tx.execute(
            "DELETE FROM history WHERE id<=?",
            [i64::try_from(s.s.stats.events.saturating_sub(keep))?],
        )?;
    }
    tx.commit()?;
    Ok(())
}
fn run(
    mut sim: Sim,
    end: u64,
    workers: usize,
    path: Option<&str>,
    keep: u64,
    brief: bool,
    report: bool,
    audit: bool,
) -> Result<Sim> {
    let mut db = path.map(Connection::open).transpose()?;
    if let Some(c) = &db {
        c.execute_batch("CREATE TABLE IF NOT EXISTS history(id INTEGER PRIMARY KEY,minute INTEGER,actor INTEGER,room INTEGER,peer INTEGER,kind TEXT,system TEXT,json TEXT);CREATE INDEX IF NOT EXISTS by_actor ON history(actor,minute);")?;
        if c.query_row("SELECT COUNT(*) FROM history", [], |r| r.get::<_, i64>(0))? > 0 {
            return Err("choose a fresh history file for this run".into());
        }
    }
    let start = sim.s.clock.now;
    if end < start {
        return Err("cannot reverse time".into());
    }
    let n = sim.s.data.people.len();
    let before = sim.s.stats.clone();
    sim.parallel = workers > 1;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .build()?;
    let mut io = 0.;
    // An audit reads every event, so its chunk has to fit the kernel event ring.
    let chunk = if audit {
        audit_chunk(n)
    } else if db.is_some() {
        720
    } else {
        1440
    };
    let mut tally = audit.then(|| Audit {
        stock: sim.s.stock.clone(),
        ..Audit::default()
    });
    let t = Instant::now();
    while sim.s.clock.now < end {
        let last = sim.s.stats.events;
        let until = end.min(sim.s.clock.now + chunk);
        if sim.parallel {
            pool.install(|| sim.advance(until))
        } else {
            sim.advance(until)
        }
        sim.check();
        if let Some(a) = tally.as_mut() {
            a.absorb(&sim, last)?
        }
        if let Some(c) = db.as_mut() {
            let t = Instant::now();
            flush(c, &sim, last, keep, brief)?;
            io += t.elapsed().as_secs_f64()
        }
    }
    if let Some(a) = &tally {
        a.report(&sim, chunk)
    }
    let elapsed = t.elapsed().as_secs_f64().max(1e-9);
    let stats = &sim.s.stats;
    let bytes = serde_json::to_vec(&sim.snapshot())?.len();
    println!(
        "n={n} workers={workers} minutes={} elapsed={elapsed:.5}s sim_s/s={:.0} decisions/s={:.0} events/s={:.0} evaluate_ms={:.2} commit_ms={:.2} sqlite_ms={:.2} queue={} snapshot_bytes={bytes}",
        end - start,
        (end - start) as f64 * 60. / elapsed,
        (stats.decisions - before.decisions) as f64 / elapsed,
        (stats.events - before.events) as f64 / elapsed,
        sim.eval_ns as f64 / 1e6,
        sim.commit_ns as f64 / 1e6,
        io * 1000.,
        sim.s.clock.queue.len()
    );
    if report {
        println!(
            "{} / {} circa {} | seed {} | minute {end} | cumulative totals\n{stats:#?}",
            sim.s.data.settlements[0].name, sim.s.data.island, sim.s.data.year, sim.s.seed
        );
        for (j, town) in sim.s.data.settlements.iter().enumerate() {
            let name = &town.name;
            let local: Vec<_> = sim
                .s
                .data
                .people
                .iter()
                .filter(|p| sim.s.data.district(p.home) == j)
                .collect();
            let m = local.iter().filter(|p| p.machine.is_some()).count();
            println!("{name} | {} biological + {m} Icons", local.len() - m);
        }
        for (j, r) in sim.s.data.resources.iter().enumerate() {
            println!(
                "{} / {} ({:?}): {} kg remaining, {} kg harvested",
                sim.s.data.landmarks[r.site].name, r.name, r.origin, r.kg, stats.harvested[j]
            );
        }
        println!("Conditions {:?}", sim.weather());
        let mut hunger = 0;
        let mut positive = 0;
        let mut negative = 0;
        let mut memories = 0;
        for p in &sim.s.data.people {
            let a = sim.get(p.id);
            hunger += a.hungry;
            memories += a.memories.len();
            positive += a.bonds.values().filter(|b| b.trust > 0).count();
            negative += a.bonds.values().filter(|b| b.trust < 0).count();
            println!("{:14} {:?} hungry_checks={}", p.name, a.counts, a.hungry)
        }
        println!(
            "unfulfilled hunger checks={hunger} positive ties={positive} negative ties={negative} memories={memories} recent events={} invariant violations=0 (fail-fast)",
            sim.s.events.len()
        );
    }
    Ok(sim)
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
    let workers = num("--workers", if has("--bench") { 4 } else { 1 })? as usize;
    if workers == 0 {
        return Err("workers must be positive".into());
    }
    if has("--bench") {
        for n in [15, VILLAGE, 100, 500, 1000] {
            for w in [1, workers] {
                run(
                    Sim::new(seed, n),
                    days * 1440,
                    w,
                    None,
                    0,
                    false,
                    false,
                    false,
                )?;
            }
        }
        return Ok(());
    }
    let sim = if let Some(path) = val("--load") {
        load(&fs::read(path)?)?
    } else {
        Sim::new(seed, if has("--original") { 15 } else { VILLAGE })
    };
    let end = num("--until", sim.s.clock.now + days * 1440)?;
    let sim = run(
        sim,
        end,
        workers,
        val("--history"),
        num("--retain", 0)?,
        has("--brief"),
        has("--report"),
        has("--audit"),
    )?;
    if let Some(path) = val("--save") {
        use std::io::Write;
        let bytes = serde_json::to_vec(&sim.snapshot())?;
        fs::File::create_new(path)?.write_all(&bytes)?
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn bytes(s: &Sim) -> Vec<u8> {
        serde_json::to_vec(&s.snapshot()).unwrap()
    }
    #[test]
    fn legacy_active_snapshot() {
        let mut sim = Sim::new(42, VILLAGE);
        sim.advance(12345);
        // The old preview centered all doorways.
        let (mut original, agents) = sim.snapshot();
        for r in &mut original.data.rooms {
            r.door_x = 0.;
            r.entry = None;
            r.beds.clear();
        }
        let mut sim = Sim::restore(original, agents).unwrap();
        let mut old = serde_json::to_value(sim.snapshot()).unwrap();
        for a in old[1].as_array_mut().unwrap() {
            a.as_object_mut().unwrap().remove("seat");
        }
        let state = &mut old[0];
        state["version"] = 1.into();
        let data = &mut state["data"];
        data["version"] = 1.into();
        data["settlement"] = "Kettle Reach".into();
        data["east"] = "Lantern Bay".into();
        data.as_object_mut().unwrap().remove("settlements");
        for room in data["rooms"].as_array_mut().unwrap() {
            room.as_object_mut()
                .unwrap()
                .retain(|k, _| k != "key" && k != "town" && k != "door_x");
        }
        for (o, id) in data["objects"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .zip([1, 2, 41, 42])
        {
            o.as_object_mut()
                .unwrap()
                .retain(|k, _| !matches!(k.as_str(), "key" | "location" | "supply" | "tables"));
            o["room"] = id.into();
        }
        let mut restored = load(&serde_json::to_vec(&old).unwrap()).unwrap();
        // A v1 save carries no seat field, so restore re-derives dining slots in
        // resident order. Every other byte must match at the restore boundary.
        let without_seats = |s: &Sim| {
            let mut v = serde_json::to_value(s.snapshot()).unwrap();
            for a in v[1].as_array_mut().unwrap() {
                a.as_object_mut().unwrap().remove("seat");
            }
            serde_json::to_vec(&v).unwrap()
        };
        assert!(without_seats(&restored) == without_seats(&sim));
        // Occupancy and inbound reservations survive the migration; only the
        // seat indices are re-derived.
        assert_eq!(restored.seats, sim.seats);
        assert_eq!(restored.reserved, sim.reserved);
        assert!(restored.seats.iter().sum::<usize>() > 0);
        assert!(restored.reserved.iter().sum::<usize>() > 0);
        sim.advance(14400);
        restored.advance(14400);
        assert!(bytes(&restored) == bytes(&sim));
        old[0]["data"]["objects"][0]["room"] = 42.into();
        assert!(load(&serde_json::to_vec(&old).unwrap()).is_err());
    }
    #[test]
    fn continuation_and_workers() {
        let mut s = Sim::new(42, VILLAGE);
        assert_eq!(bytes(&s), bytes(&Sim::new(42, VILLAGE)));
        s.advance(754);
        let mut a = load(&bytes(&s)).unwrap();
        a.parallel = true;
        rayon::ThreadPoolBuilder::new()
            .num_threads(4)
            .build()
            .unwrap()
            .install(|| a.advance(6500));
        let mut b = Sim::new(42, VILLAGE);
        b.advance(6500);
        assert_eq!(bytes(&a), bytes(&b));
    }
    #[test]
    fn archive() {
        let mut db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE history(id INTEGER PRIMARY KEY,t,a,r,p,k,s,j)")
            .unwrap();
        let mut s = Sim::new(42, VILLAGE);
        s.advance(750);
        flush(&mut db, &s, 0, 20, false).unwrap();
        assert_eq!(
            db.query_row("SELECT COUNT(*) FROM history", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            20
        )
    }
    fn audited(seed: u64, people: usize, minutes: u64, chunk: u64) -> (Audit, Sim) {
        let mut sim = Sim::new(seed, people);
        let mut audit = Audit::default();
        let mut prior = 0;
        while sim.s.clock.now < minutes {
            let until = minutes.min(sim.s.clock.now + chunk);
            sim.advance(until);
            audit.absorb(&sim, prior).unwrap();
            prior = sim.s.stats.events;
        }
        (audit, sim)
    }
    #[test]
    fn audit_folds_every_event_without_touching_the_kernel() {
        let (audit, run) = audited(42, 15, 4320, audit_chunk(15));
        let mut plain = Sim::new(42, 15);
        plain.advance(4320);
        assert_eq!(audit.seen, run.s.stats.events);
        assert!(audit.first > 0 && audit.first < audit.last);
        assert!((4000..=4320).contains(&audit.last));
        let meals: u64 = (0..15).map(|i| run.get(i).counts[&Act::Eat]).sum();
        assert!(meals > 0);
        assert_eq!(audit.acts["Eat"], meals);
        let service_meals = audit.meals.values().sum::<u64>();
        assert!(service_meals > 0 && audit.meals_without_service > 0);
        assert_eq!(service_meals + audit.meals_without_service, meals);
        assert_eq!(
            audit.failures.values().sum::<u64>(),
            run.s.stats.failed,
            "{:?}",
            audit.failures
        );
        assert!(audit.deliveries.values().sum::<u64>() > 0);
        assert_eq!(
            serde_json::to_vec(&run.snapshot()).unwrap(),
            serde_json::to_vec(&plain.snapshot()).unwrap()
        );
    }
    #[test]
    fn audit_totals_ignore_chunk_size() {
        let (daily, _) = audited(7, 15, 2880, 1440);
        let (quarter, _) = audited(7, 15, 2880, 360);
        assert_eq!(daily.seen, quarter.seen);
        assert_eq!(daily.acts, quarter.acts);
        assert_eq!(daily.failures, quarter.failures);
        assert_eq!(daily.signs, quarter.signs);
        assert_eq!(daily.deliveries, quarter.deliveries);
        assert_eq!(daily.meals, quarter.meals);
        assert_eq!(daily.meals_without_service, quarter.meals_without_service);
        assert_eq!(daily.shares, quarter.shares);
        assert!(daily.acts.contains_key("Eat"));
        assert!(
            daily.failures.is_empty() == quarter.failures.is_empty(),
            "{:?} {:?}",
            daily.failures,
            quarter.failures
        );
    }
    #[test]
    fn audit_stops_when_the_kernel_ring_drops_events() {
        let mut sim = Sim::new(42, VILLAGE);
        let mut audit = Audit::default();
        for _ in 0..4 {
            let now = sim.s.clock.now;
            sim.advance(now + 1440);
            if audit.absorb(&sim, 0).is_err() {
                return;
            }
        }
        panic!("the audit accepted a chunk larger than the event ring")
    }
}
