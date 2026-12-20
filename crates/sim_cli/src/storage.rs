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
#[cfg(test)]
mod tests {
    use super::*;

    const EXISTING: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");

    #[test]
    fn cli_save_rejects_existing_file() {
        let before = fs::read(EXISTING).unwrap();
        let error = check_save_path(EXISTING).unwrap_err().to_string();
        assert!(error.contains(EXISTING) && error.contains("already exists"));
        assert_eq!(fs::read(EXISTING).unwrap(), before);
    }

    #[test]
    fn cli_save_names_missing_folder() {
        let folder = "missing-cli-save-folder";
        let error = check_save_path(&format!("{folder}/run.json"))
            .unwrap_err()
            .to_string();
        assert!(error.contains(folder) && error.contains("missing"));
    }

    #[test]
    fn cli_save_distinguishes_bad_load_from_missing_file() {
        let error = load_file(EXISTING).err().unwrap().to_string();
        assert!(error.contains(EXISTING) && error.contains("not a sim_cli save"));
        let missing = "missing-cli-save-folder/run.json";
        let error = load_file(missing).err().unwrap().to_string();
        assert!(error.contains(missing) && error.contains("cannot read"));
    }

    fn bytes(s: &Sim) -> Vec<u8> {
        serde_json::to_vec(&s.save_view()).unwrap()
    }
    #[test]
    fn resident_identity_survives_opening_roster_edits_and_resume() {
        let mut opening = Sim::new(42, VILLAGE);
        let legacy = bytes(&opening);
        assert!(
            !std::str::from_utf8(&legacy)
                .unwrap()
                .contains("\"inactive\"")
        );
        let mut unchanged = load(&legacy).unwrap();
        assert_eq!(bytes(&unchanged), legacy);

        let (mut state, mut agents) = unchanged.snapshot();
        opening.advance(480);
        unchanged.advance(480);
        assert_eq!(bytes(&opening), bytes(&unchanged));
        assert_eq!(opening.state().clock.queue, unchanged.state().clock.queue);
        let by_name = |name: &str| {
            state
                .data
                .people
                .iter()
                .find(|p| p.name == name)
                .unwrap()
                .id
        };
        let lio = by_name("Lio Park");
        let kit = by_name("Kit Snow");
        let bo = by_name("Bo Vale");
        let original_appearance = state.data.people[lio].body_tone_source();
        let trust = agents[lio].bonds[&bo].trust;
        let history = agents[kit].memories.clone();
        assert!(history.iter().any(|(_, line)| line == "Bo covered a shift"));
        Sim::edit_roster_scene(&mut state, &mut agents);
        let mut edited = Sim::restore(state, agents).unwrap();

        assert_eq!(edited.active_residents().count(), VILLAGE);
        assert_eq!(edited.active_residents().nth(kit).unwrap().id, kit + 1);
        assert_eq!(edited.active_resident(VILLAGE).unwrap().name, "Mina Fen");
        assert_eq!(edited.active_resident(lio).unwrap().name, "Lio Park");
        assert!(edited.active_resident(kit).is_none());
        assert_eq!(edited.state().data.people[kit].name, "Kit Snow");
        assert_eq!(edited.get(kit).memories, history);
        assert_eq!(edited.get(lio).bonds[&bo].trust, trust);

        let wake = edited.get(VILLAGE).end.max(edited.get(kit).end);
        edited.advance(wake);
        assert!(edited.get(VILLAGE).end > wake);
        assert_eq!(edited.get(kit).act, Act::Wake);
        assert!(edited.get(kit).end <= wake);
        assert!(!edited.occupants(edited.get(kit).room).contains(&kit));

        let saved = bytes(&edited);
        let resumed = load(&saved).unwrap();
        assert_eq!(bytes(&resumed), saved);
        assert_eq!(resumed.state().clock.queue, edited.state().clock.queue);
        let data = &resumed.state().data;
        let child = &data.people[lio];
        assert!(child.family.parents.contains(&kit));
        assert_eq!(data.people[child.body_parent().unwrap()].name, "Kit Snow");
        assert_eq!(child.body_tone_source(), original_appearance);
        assert!(resumed.active_resident(kit).is_none());
        assert_eq!(resumed.get(kit).memories, history);
    }

    #[test]
    fn family_body_plans_survive_save_and_resume() {
        let sim = Sim::new(42, VILLAGE);
        let data = &sim.state().data;
        let resident = |name: &str| data.people.iter().find(|p| p.name == name).unwrap().id;
        let lio = resident("Lio Park");
        let kit = resident("Kit Snow");
        let may = resident("May Rook");
        let teddy = resident("Teddy Quill");
        let marit = resident("Marit Quill");
        let wynn = resident("Wynn Quill");

        let restored = load(&bytes(&sim)).unwrap();
        assert_eq!(bytes(&sim), bytes(&restored));
        let data = &restored.state().data;
        let lio_record = &data.people[lio];
        assert_eq!(lio_record.family.parents, [kit, may]);
        assert_ne!(data.people[kit].body, data.people[may].body);
        assert_eq!(lio_record.body, data.people[kit].body);
        assert_eq!(lio_record.body_parent(), Some(kit));
        assert_eq!(lio_record.body_tone_source(), kit);
        assert_eq!(data.bodies[lio_record.body].key, "engineered-otter");
        assert_eq!(data.people[teddy].family.caregivers, [marit]);
        assert_eq!(data.bodies[data.people[teddy].body].key, "engineered-wolf");
        assert_eq!(data.people[teddy].body_parent(), None);
        assert_eq!(data.people[teddy].body_tone_source(), teddy);
        assert_eq!(data.people[wynn].home, data.people[teddy].home);
        assert!(data.people[wynn].family.caregivers.is_empty());

        let (mut state, agents) = restored.snapshot();
        state.data.people[lio].family.parents.reverse();
        let reordered = Sim::restore(state.clone(), agents.clone()).unwrap();
        assert_eq!(reordered.state().data.people[lio].body_parent(), Some(kit));
        state.data.people[may].body = data.people[kit].body;
        let same_species = Sim::restore(state.clone(), agents.clone()).unwrap();
        assert_eq!(same_species.state().data.people[lio].body, lio_record.body);
        state.data.people[lio].family.parents = vec![resident("Tanny")];
        assert!(Sim::restore(state, agents).is_err());

        let mut legacy: serde_json::Value = serde_json::from_slice(&bytes(&sim)).unwrap();
        let saved_data = &mut legacy[0]["data"];
        for person in saved_data["people"].as_array_mut().unwrap() {
            person.as_object_mut().unwrap().remove("family");
        }
        for body in saved_data["bodies"].as_array_mut().unwrap() {
            body.as_object_mut().unwrap().remove("key");
        }
        let legacy = load(&serde_json::to_vec(&legacy).unwrap()).unwrap();
        let legacy_data = &legacy.state().data;
        assert_eq!(legacy_data.people[lio].body, lio_record.body);
        assert_eq!(legacy_data.bodies[lio_record.body].key, "engineered-otter");
        assert_eq!(legacy_data.people[lio].body_parent(), None);
        assert_eq!(legacy_data.people[lio].body_tone_source(), lio);
    }

    #[test]
    fn typed_cause_links_survive_save_and_older_saves_read_them_as_recorded() {
        let mut sim = Sim::reach_repair_scene(42, true);
        sim.advance(power::REPAIR_SCENE_MINUTE);
        let shift = sim
            .state()
            .events
            .iter()
            .rev()
            .find(|e| e.kind == "changed shift")
            .expect("the feeder outage moved a shift")
            .clone();
        assert!(shift.links.iter().any(|c| c.why == Why::Disrupted));
        let restored = load(&bytes(&sim)).unwrap();
        assert_eq!(bytes(&sim), bytes(&restored));
        assert_eq!(restored.state().event(shift.id).unwrap().links, shift.links);
        assert_eq!(
            Lookup::chain(&restored, shift.id),
            Lookup::chain(&sim, shift.id)
        );
        // A save written before links existed loads with the same parents,
        // each read as a plain recorded cause.
        let mut legacy: serde_json::Value = serde_json::from_slice(&bytes(&sim)).unwrap();
        for e in legacy[0]["events"].as_array_mut().unwrap() {
            e.as_object_mut().unwrap().remove("links");
        }
        let legacy = load(&serde_json::to_vec(&legacy).unwrap()).unwrap();
        let old = legacy.state().event(shift.id).unwrap();
        assert!(old.links.is_empty());
        assert_eq!(old.parents, shift.parents);
        assert!(old.causes().iter().all(|c| c.why == Why::Recorded));
        assert_eq!(Lookup::status(&legacy, shift.id), causes::Status::Traced);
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
