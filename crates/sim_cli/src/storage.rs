//! Trusted local saves and the optional SQLite event archive.
use crate::Result;
use rusqlite::{Connection, params};
use sim_core::*;
use std::{fs, io::ErrorKind, path::Path};

pub(super) fn check_save_path(path: &str) -> Result<()> {
    let target = Path::new(path);
    if target.as_os_str().is_empty() {
        return Err("--save needs a file name".into());
    }
    if let Some(parent) = target.parent()
        && !parent.as_os_str().is_empty()
        && !parent.is_dir()
    {
        return Err(format!(
            "cannot save to {path}: folder {} is missing or is not a directory",
            parent.display()
        )
        .into());
    }
    // Even a dangling symlink occupies the name for create_new.
    match target.symlink_metadata() {
        Ok(_) => Err(format!("cannot save to {path}: it already exists. Pick a new name").into()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("cannot check save path {path}: {error}").into()),
    }
}

pub(super) fn load_file(path: &str) -> Result<Sim> {
    let bytes = fs::read(path).map_err(|error| format!("cannot read {path}: {error}"))?;
    load(&bytes).map_err(|error| format!("{path} is not a sim_cli save: {error}").into())
}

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
