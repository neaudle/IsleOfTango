//! Trusted save migration and the optional SQLite event archive.
use crate::Result;
use rusqlite::{Connection, params};
use sim_core::*;
pub(super) fn load(bytes: &[u8]) -> Result<Sim> {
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

pub(super) fn open_history(path: &str) -> Result<Connection> {
    let c = Connection::open(path)?;
    c.execute_batch("CREATE TABLE IF NOT EXISTS history(id INTEGER PRIMARY KEY,minute INTEGER,actor INTEGER,room INTEGER,peer INTEGER,kind TEXT,system TEXT,json TEXT);CREATE INDEX IF NOT EXISTS by_actor ON history(actor,minute);")?;
    if c.query_row("SELECT COUNT(*) FROM history", [], |r| r.get::<_, i64>(0))? > 0 {
        return Err("choose a fresh history file for this run".into());
    }
    Ok(c)
}

pub(super) fn flush(db: &mut Connection, s: &Sim, last: u64, keep: u64, brief: bool) -> Result<()> {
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
}
