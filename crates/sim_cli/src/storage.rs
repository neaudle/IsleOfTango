//! Trusted local saves and the optional SQLite event archive.
use crate::Result;
use rusqlite::{Connection, params};
use sim_core::*;
pub(super) fn load(bytes: &[u8]) -> Result<Sim> {
    let (state, agents) = serde_json::from_slice(bytes)?;
    Ok(Sim::restore(state, agents)?)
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
    if s.state().stats.events - last > s.state().events.len() as u64 {
        return Err("history buffer exceeded".into());
    }
    {
        let mut stmt = tx.prepare_cached("INSERT INTO history VALUES(?,?,?,?,?,?,?,?)")?;
        for e in s
            .state()
            .events
            .iter()
            .rev()
            .take((s.state().stats.events - last) as usize)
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
            [i64::try_from(s.state().stats.events.saturating_sub(keep))?],
        )?;
    }
    tx.commit()?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn bytes(s: &Sim) -> Vec<u8> {
        serde_json::to_vec(&s.save_view()).unwrap()
    }
    #[test]
    fn active_snapshot_rebuilds_occupancy_and_schedule() {
        let mut sim = Sim::new(42, VILLAGE);
        for minute in 1..=1440 {
            sim.advance(minute);
            if sim.occupied_seats().iter().sum::<usize>() > 0
                && sim.inbound().iter().sum::<usize>() > 0
            {
                break;
            }
        }
        let mut restored = load(&bytes(&sim)).unwrap();
        assert_eq!(sim.state().clock.queue, restored.state().clock.queue);
        assert_eq!(bytes(&sim), bytes(&restored));
        assert_eq!(restored.occupied_seats(), sim.occupied_seats());
        assert_eq!(restored.inbound(), sim.inbound());
        assert!(restored.occupied_seats().iter().sum::<usize>() > 0);
        assert!(restored.inbound().iter().sum::<usize>() > 0);
        sim.advance(14400);
        restored.advance(14400);
        assert!(bytes(&restored) == bytes(&sim));
        for versions in [(1, 1), (1, 2), (2, 2), (SAVE_VERSION, 1)] {
            let (mut state, agents) = sim.snapshot();
            state.version = versions.0;
            state.data.version = versions.1;
            assert!(load(&serde_json::to_vec(&(state, agents)).unwrap()).is_err());
        }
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
