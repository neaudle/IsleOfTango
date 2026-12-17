use rusqlite::{Connection, params};
use sim_core::*;
use std::{error::Error, fs, time::Instant};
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
    let t = Instant::now();
    while sim.s.clock.now < end {
        let last = sim.s.stats.events;
        let until = end.min(sim.s.clock.now + if db.is_some() { 720 } else { 1440 });
        if sim.parallel {
            pool.install(|| sim.advance(until))
        } else {
            sim.advance(until)
        }
        sim.check();
        if let Some(c) = db.as_mut() {
            let t = Instant::now();
            flush(c, &sim, last, keep, brief)?;
            io += t.elapsed().as_secs_f64()
        }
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
                "{} / {}: {} kg remaining, {} kg harvested",
                sim.s.data.landmarks[r.site].name, r.name, r.kg, stats.harvested[j]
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
                run(Sim::new(seed, n), days * 1440, w, None, 0, false, false)?;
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
        assert!(bytes(&restored) == bytes(&sim));
        assert_eq!(restored.seats.iter().sum::<usize>(), 1);
        assert_eq!(restored.reserved.iter().sum::<usize>(), 3);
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
}
