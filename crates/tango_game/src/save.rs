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

fn store(path: &Path, play: &Play) -> Result<(), String> {
    let data = snapshot(&play.game)?;
    let mode = match play.cam {
        CamMode::Chase => "drive",
        CamMode::Mount => "mount",
        CamMode::Cinema | CamMode::Free => "cinema",
    };
    // Finish writing beside the destination before replacing a good save.
    let mut temp = path.as_os_str().to_owned();
    temp.push(format!(".{}.tmp", std::process::id()));
    let mut file = File::create_new(&temp).map_err(|e| e.to_string())?;
    let written = writeln!(file, "{mode}").and_then(|_| file.write_all(data.as_bytes())).and_then(|_| file.sync_all());
    drop(file);
    written.and_then(|_| fs::rename(&temp, path)).map_err(|e| {
        let _ = fs::remove_file(temp);
        e.to_string()
    })
}

pub fn install(app: &mut App, path: String) {
    app.add_systems(Last, move |mut exit: MessageReader<AppExit>, play: Res<Play>| {
        if exit.read().any(|event| matches!(event, AppExit::Success)) {
            match store(Path::new(&path), &play) {
                Ok(()) => println!("Saved island to {path}"),
                Err(e) => eprintln!("Could not save island to {path}: {e}"),
            }
        }
    });
}
