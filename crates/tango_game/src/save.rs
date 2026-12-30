// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! One file to an island. `slots` and `shelf` say which.
use crate::{CamMode, Game, Play, camera::Rig, chase::Chase, mount::Mount};
use bevy::prelude::*;
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use tango_core::game::save::{Checkpoint, opens, resume};

/// The last save did not reach the disk. The menu says so.
pub static FAILED: AtomicBool = AtomicBool::new(false);

// The lens filters and director's current shot belong to this session,
// independently of the simulation. Never restore pressed buttons.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Session {
    pub mode: CamMode,
    rig: Rig,
    mount: Mount,
    chase: Chase,
    glance: f32,
    cinema: Option<tango_core::cinema::Director>,
    folded: bool,
    /// Island time, for a list of islands to show without opening them.
    #[serde(default)]
    clock: f64,
}

impl Session {
    pub fn load(self, game: Game, windowless: bool) -> (Play, Rig) {
        let mut play = Play::new(game, windowless);
        play.paused = true;
        play.cam = self.mode;
        play.mount = self.mount;
        play.chase = self.chase;
        play.glance = self.glance;
        play.cinema = self.cinema;
        play.chart.folded = self.folded;
        (play, self.rig)
    }

    fn legacy(game: &Game, mode: CamMode) -> Self {
        let mut rig = Rig::behind(&game.rover);
        rig.focus.y += 0.28;
        Self {
            mode, rig, mount: default(), chase: default(), glance: 0.0,
            cinema: (mode == CamMode::Cinema).then(|| tango_core::cinema::Director::new(game)),
            folded: false, clock: game.clock,
        }
    }
}

pub fn open(path: &Path) -> Result<Option<(Game, Session)>, String> {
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
    let (header, data) = file.split_once('\n').ok_or("missing session header")?;
    let game = resume(data)?;
    let session = match header {
        "drive" => Session::legacy(&game, CamMode::Chase),
        "mount" => Session::legacy(&game, CamMode::Mount),
        "cinema" => Session::legacy(&game, CamMode::Cinema),
        _ => view(header)?,
    };
    Ok(Some((game, session)))
}

fn view(header: &str) -> Result<Session, String> {
    let (check, view) = header.strip_prefix("View 1 ").and_then(|v| v.split_once(' ')).ok_or("unrecognized session")?;
    if check != format!("{:08x}", crc32fast::hash(view.as_bytes())) {
        return Err("damaged session view".into());
    }
    ron::from_str(view).map_err(|e| e.to_string())
}

/// The island time of a save, from its first two lines, if this build opens it.
pub fn peek(header: &str, island: &str) -> Option<f64> {
    view(header).ok().filter(|_| opens(island)).map(|v| v.clock)
}

#[cfg(test)]
pub fn now(play: &Play, rig: &Rig, path: &str) -> Result<(), String> {
    Save::capture(play, rig)?.write(path)
}

struct Save {
    island: Checkpoint,
    session: Session,
}

impl Save {
    fn capture(play: &Play, rig: &Rig) -> Result<Self, String> {
        let session = Session {
            mode: play.cam,
            rig: rig.clone(),
            mount: play.mount.clone(),
            chase: play.chase.clone(),
            glance: play.glance,
            cinema: play.cinema.clone(),
            folded: play.chart.folded,
            clock: play.game.clock,
        };
        Ok(Self { island: Checkpoint::capture(&play.game)?, session })
    }

    fn write(self, path: &str) -> Result<(), String> {
        let view = ron::to_string(&self.session).map_err(|e| e.to_string())?;
        let data = format!("View 1 {:08x} {view}\n{}", crc32fast::hash(view.as_bytes()), self.island.encode()?);
        store(Path::new(path), &data)
    }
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
    let done = task.join().unwrap_or_else(|_| Err("save thread stopped".into()));
    FAILED.store(done.is_err(), Ordering::Relaxed);
    if let Err(why) = done {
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
    app.add_systems(Last, move |mut exit: MessageReader<AppExit>, play: Res<Play>, rig: Res<Rig>| {
        let closing = exit.read().any(|event| matches!(event, AppExit::Success));
        let now = play.game.clock;
        pause_requested |= play.paused && now > last;
        // One writer per session. Never let an earlier checkpoint replace
        // the last frame, even if the player closes while the disk is busy.
        if pending.as_ref().is_some_and(|task| closing || task.is_finished()) {
            finish(pending.take().unwrap(), &path);
        }
        if play.menu.untouched() {
            // Nobody has begun to play, or it is being thrown away.
            (last, pause_requested) = (now, false);
        } else if closing {
            match Save::capture(&play, &rig).and_then(|save| save.write(&path)) {
                Ok(()) => println!("Saved island to {path}"),
                Err(e) => eprintln!("Could not save island to {path}: {e}"),
            }
        } else if pending.is_none() && (pause_requested || !play.hurry.on() && now - last >= seconds * tango_core::game::TIME_RATE) {
            last = now;
            pause_requested = false;
            // Freeze one coherent frame before releasing the simulation.
            // The worker scans tracks, encodes both parts and writes the file.
            let target = path.clone();
            match Save::capture(&play, &rig).and_then(|save| {
                std::thread::Builder::new()
                    .spawn(move || save.write(&target))
                    .map_err(|e| e.to_string())
            }) {
                Ok(task) => pending = Some(task),
                Err(e) => eprintln!("Could not start save to {path}: {e}"),
            }
        }
    });
}
