// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! An explicit save path keeps playtests and separate islands independent.
use crate::{CamMode, Game, Play};
use bevy::prelude::*;
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::Path;
use tango_core::game::save::{resume, snapshot};

pub fn open(path: &Path) -> Result<Option<(Game, CamMode)>, String> {
    let file = match fs::read_to_string(path) {
        Ok(data) => data,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
            if !parent.is_dir() || path.is_symlink() {
                return Err("save location unavailable".into());
            }
            return Ok(None);
        }
        Err(e) => return Err(e.to_string()),
    };
    let (mode, data) = file.split_once('\n').ok_or("missing session header")?;
    let camera = match mode {
        "drive" => CamMode::Chase,
        "mount" => CamMode::Mount,
        "cinema" => CamMode::Cinema,
        _ => return Err("unrecognized session".into()),
    };
    Ok(Some((resume(data)?, camera)))
}

fn capture(play: &Play) -> Result<String, String> {
    let data = snapshot(&play.game)?;
    let mode = match play.cam {
        CamMode::Chase => "drive",
        CamMode::Mount => "mount",
        CamMode::Cinema | CamMode::Free => "cinema",
    };
    Ok(format!("{mode}\n{data}"))
}

fn store(path: &Path, data: &str) -> Result<(), String> {
    // Finish writing beside the destination before replacing a good save.
    let mut temp = path.as_os_str().to_owned();
    // A crash can leave the previous temporary file behind, even with
    // the same process ID after a restart.
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    temp.push(format!(".{}.{}.tmp", std::process::id(), stamp.as_nanos()));
    let mut file = File::create_new(&temp).map_err(|e| e.to_string())?;
    let written = file.write_all(data.as_bytes()).and_then(|_| file.sync_all());
    drop(file);
    written.and_then(|_| fs::rename(&temp, path)).map_err(|e| {
        let _ = fs::remove_file(temp);
        e.to_string()
    })
}

type WriteTask = std::thread::JoinHandle<Result<(), String>>;

fn finish(task: WriteTask, path: &str) {
    if let Err(why) = task.join().unwrap_or_else(|_| Err("save thread stopped".into())) {
        eprintln!("Could not save island to {path}: {why}");
    }
}

pub fn install(app: &mut App, path: String) {
    checkpoints(app, path, 60.0);
}

pub(crate) fn checkpoints(app: &mut App, path: String, seconds: f64) {
    // Count time actually spent on the island, including time watching it.
    let mut last = app.world().resource::<Play>().game.clock;
    let mut pending: Option<WriteTask> = None;
    let mut pause_requested = false;
    app.add_systems(Last, move |mut exit: MessageReader<AppExit>, play: Res<Play>| {
        let closing = exit.read().any(|event| matches!(event, AppExit::Success));
        let now = play.game.clock;
        pause_requested |= play.paused && now > last;
        // One writer per session. Never let an earlier checkpoint replace
        // the last frame, even if the player closes while the disk is busy.
        if pending.as_ref().is_some_and(|task| closing || task.is_finished()) {
            finish(pending.take().unwrap(), &path);
        }
        if closing {
            match capture(&play).and_then(|data| store(Path::new(&path), &data)) {
                Ok(()) => println!("Saved island to {path}"),
                Err(e) => eprintln!("Could not save island to {path}: {e}"),
            }
        } else if pending.is_none() && (pause_requested || !play.hurry.on() && now - last >= seconds * tango_core::game::TIME_RATE) {
            last = now;
            pause_requested = false;
            // Freeze one coherent frame before releasing the simulation.
            // Only the owned bytes cross threads, never live tracks or tide.
            let target = path.clone();
            match capture(&play).and_then(|data| {
                std::thread::Builder::new()
                    .spawn(move || store(Path::new(&target), &data))
                    .map_err(|e| e.to_string())
            }) {
                Ok(task) => pending = Some(task),
                Err(e) => eprintln!("Could not start save to {path}: {e}"),
            }
        }
    });
}
