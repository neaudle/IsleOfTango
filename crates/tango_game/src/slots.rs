// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Decide which island to read and which, if any, the game owns until exit.
use crate::{Game, arg_after, save};
use std::fs::{File, OpenOptions};
use std::path::Path;

pub struct Slot {
    pub path: String,
    _lock: File,
}

impl Slot {
    pub fn claim(path: &str) -> Result<Self, String> {
        // A checkpoint replaces the island file. Lock a stable sibling instead,
        // and never unlink it (another process may already have it open).
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(format!("{path}.lock"))
            .map_err(|e| format!("Cannot lock island {path}: {e}"))?;
        lock.try_lock().map_err(|e| match e {
            std::fs::TryLockError::WouldBlock => format!(
                "Island {path} is already in use. Use --from {path} to play a temporary copy."
            ),
            _ => format!("Cannot lock island {path}: {e}"),
        })?;
        if Path::new(path).is_symlink() {
            return Err(format!("Use the actual save path instead of the symbolic link {path}"));
        }
        Ok(Self { path: path.into(), _lock: lock })
    }
}

fn file<'a>(args: &'a [String], flag: &str) -> Result<Option<&'a str>, String> {
    let Some(rest) = arg_after(args, flag) else { return Ok(None) };
    if rest.iter().any(|a| a == flag) {
        return Err(format!("Specify {flag} only once"));
    }
    rest.first().filter(|p| !p.is_empty() && !p.starts_with("--"))
        .map(|p| Some(p.as_str())).ok_or_else(|| format!("{flag} needs a file path"))
}

pub type Island = (Game, save::Session);

pub fn start(args: &[String], capture: bool) -> Result<(Option<Slot>, Option<Island>), String> {
    let from = file(args, "--from")?;
    let target = file(args, "--save")?;
    if capture && (target.is_some() || from.is_some()) {
        return Err("--save and --from cannot be used with still captures".into());
    }
    let read = |path: &str| save::open(Path::new(path))
        .map_err(|why| format!("Cannot open island {path}: {why}"));
    if let Some(source) = from {
        // Read one complete checkpoint. The source may still be in play.
        let island = read(source)?.ok_or_else(|| format!("No saved island at {source}"))?;
        let slot = target.map(Slot::claim).transpose()?;
        if let Some(path) = target {
            if Path::new(path).try_exists().map_err(|e| e.to_string())? {
                return Err(format!("Island copy needs a new file. {path} already exists."));
            }
            println!("Playing a copy of {source}. Progress will be saved to {path}.");
        } else {
            println!("Playing a temporary copy of {source}. Progress will not be saved.");
        }
        Ok((slot, Some(island)))
    } else if let Some(path) = target {
        // Acquire ownership before reading so we never resume a stale frame.
        let slot = Slot::claim(path)?;
        let island = read(path)?;
        if island.as_ref().is_some_and(|(_, session)| session.older) {
            let copy = save::before(Path::new(path));
            std::fs::copy(path, &copy).map_err(|e| format!("Cannot keep a copy of {path}: {e}"))?;
            println!("The game has changed since {path} was saved. It is kept as it was in {}.", copy.display());
        }
        Ok((Some(slot), island))
    } else {
        Ok((None, None))
    }
}
