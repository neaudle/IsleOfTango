// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Island checkpoints. `slots` and `shelf` say which.
use crate::{CamMode, Game, Play, camera::Rig, mount::Mount};
use bevy::prelude::*;
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::Path;
use tango_core::chase::Chase;
use tango_core::game::save::{CheckError, Checkpoint, checked_body, reopen};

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
    /// The game has changed since it was put down, and nobody is where they were.
    #[serde(skip)]
    pub older: bool,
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

    fn fresh(game: &Game, mode: CamMode) -> Self {
        Self {
            mode, rig: Rig::behind(&game.rover), mount: default(), chase: Chase::behind(&game.rover), glance: 0.0,
            cinema: (mode == CamMode::Cinema).then(|| tango_core::cinema::Director::new(game)),
            folded: false, clock: game.clock, older: false,
        }
    }
}

/// As much of the view as any version of it has.
#[derive(serde::Deserialize)]
struct Glimpse {
    #[serde(default = "driving")]
    mode: CamMode,
    clock: f64,
}

fn driving() -> CamMode {
    CamMode::Chase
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
    // The first saves had one word here.
    let written = if matches!(header, "drive" | "mount" | "cinema") { header } else { checked_view(header)? };
    let (game, exactly) = reopen(data)?;
    let mut session = ron::from_str::<Session>(written).unwrap_or_else(|_| {
        let mode = match written {
            "mount" => CamMode::Mount,
            "cinema" => CamMode::Cinema,
            _ => ron::from_str::<Glimpse>(written).map_or(CamMode::Chase, |g| g.mode),
        };
        Session::fresh(&game, mode)
    });
    if !exactly {
        // Whoever was in the picture is somewhere else, and may have another number.
        session.cinema = (session.mode == CamMode::Cinema).then(|| tango_core::cinema::Director::new(&game));
        session.older = true;
    }
    Ok(Some((game, session)))
}

const VIEW: &str = "View 1 ";

fn checked_view(header: &str) -> Result<&str, String> {
    let (check, view) = header.strip_prefix(VIEW).and_then(|v| v.split_once(' ')).ok_or("unrecognized session")?;
    if check != format!("{:08x}", crc32fast::hash(view.as_bytes())) {
        return Err("damaged session view".into());
    }
    Ok(view)
}

/// The island time of a save, from its first line.
pub fn peek(header: &str) -> Option<f64> {
    ron::from_str::<Glimpse>(checked_view(header).ok()?).ok().map(|g| g.clock)
}

#[cfg(test)]
pub fn now(play: &Play, rig: &Rig, path: &str) -> Result<(), String> {
    Save::capture(play, rig).write(path, false)
}

struct Save {
    island: Checkpoint,
    session: Session,
}

impl Save {
    fn capture(play: &Play, rig: &Rig) -> Self {
        let session = Session {
            mode: play.cam,
            rig: rig.clone(),
            mount: play.mount.clone(),
            chase: play.chase.clone(),
            glance: play.glance,
            cinema: play.cinema.clone(),
            folded: play.chart.folded,
            clock: play.game.clock,
            older: false,
        };
        Self { island: Checkpoint::capture(&play.game), session }
    }

    fn write(self, path: &str, managed: bool) -> Result<(), String> {
        let view = ron::to_string(&self.session).map_err(|e| e.to_string())?;
        let header = format!("{VIEW}{:08x} {view}\n", crc32fast::hash(view.as_bytes()));
        let data = self.island.append_to(header)?;
        let path = Path::new(path);
        if managed {
            // Never rotate a damaged primary over the copy we just resumed.
            // Pausing and immediately quitting can save the very same frame.
            match fs::read(path) {
                Ok(old) if old == data.as_bytes() => return Ok(()),
                Ok(old) if !damaged(&old) => store(&previous(path), &old)?,
                Ok(_) => {}
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                Err(e) => return Err(e.to_string()),
            }
        }
        store(path, data.as_bytes())
    }
}

pub fn previous(path: &Path) -> std::path::PathBuf {
    path.with_added_extension("previous")
}

/// An island as it was before this build took it over, in case it made a poor job of it.
/// To go back to it, rename it over the save.
pub fn before(path: &Path) -> std::path::PathBuf {
    path.with_added_extension("before")
}

// Check the two envelopes without rebuilding terrain on every autosave.
// Only definite damage qualifies. A file that is something else altogether
// must be left alone.
pub fn damaged(bytes: &[u8]) -> bool {
    let mut lines = bytes.splitn(2, |&b| b == b'\n');
    let header = lines.next().unwrap();
    let Some(island) = lines.next() else {
        return VIEW.as_bytes().starts_with(header) || header.starts_with(VIEW.as_bytes());
    };
    if !header.starts_with(VIEW.as_bytes()) {
        return false;
    }
    match checked_body(island) {
        Err(CheckError::Foreign) => false,
        Err(CheckError::Incomplete | CheckError::Damaged) => true,
        Ok(_) => !std::str::from_utf8(header).is_ok_and(|line| checked_view(line).is_ok()),
    }
}

fn store(path: &Path, data: &[u8]) -> Result<(), String> {
    // Finish writing beside the destination before replacing a good save.
    let mut temp = path.as_os_str().to_owned();
    // A crash can leave the previous temporary file behind, even with
    // the same process ID after a restart.
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    temp.push(format!(".{}.{}.tmp", std::process::id(), stamp.as_nanos()));
    let mut file = File::create_new(&temp).map_err(|e| e.to_string())?;
    let written = file.write_all(data).and_then(|_| file.sync_all());
    drop(file);
    written.and_then(|_| fs::rename(&temp, path)).map_err(|e| {
        let _ = fs::remove_file(temp);
        e.to_string()
    })
}

type WriteTask = std::thread::JoinHandle<Result<(), String>>;

// Use app time for retries so a paused island can recover too.
fn report(result: Result<(), String>, path: &str, elapsed: f64) -> Option<f64> {
    result.err().map(|why| {
        eprintln!("Could not save island to {path}: {why}");
        elapsed + 5.0
    })
}

pub fn install(app: &mut App, path: String, managed: bool) {
    checkpoints(app, path, 60.0, managed);
}

pub(crate) fn checkpoints(app: &mut App, path: String, seconds: f64, managed: bool) {
    // Count time actually spent on the island, including time watching it.
    let mut last = app.world().resource::<Play>().game.clock;
    let mut pending: Option<WriteTask> = None;
    let mut pause_requested = false;
    let mut retry = None;
    app.add_systems(Last, move |time: Res<Time>, mut exit: MessageReader<AppExit>, mut play: ResMut<Play>, rig: Res<Rig>| {
        let closing = exit.read().any(|event| matches!(event, AppExit::Success));
        let now = play.game.clock;
        pause_requested |= play.paused && now > last;
        // One writer per session. Never let an earlier checkpoint replace
        // the last frame, even if the player closes while the disk is busy.
        if pending.as_ref().is_some_and(|task| closing || task.is_finished()) {
            let result = pending.take().unwrap().join().unwrap_or_else(|_| Err("save thread stopped".into()));
            retry = report(result, &path, time.elapsed_secs_f64());
        }
        if play.menu.untouched() {
            // Nobody has begun to play, or it is being thrown away.
            (last, pause_requested, retry) = (now, false, None);
        } else if closing {
            let result = Save::capture(&play, &rig).write(&path, managed);
            if result.is_ok() {
                println!("Saved island to {path}");
            }
            retry = report(result, &path, time.elapsed_secs_f64());
        } else if pending.is_none() {
            let due = match retry {
                Some(deadline) => time.elapsed_secs_f64() >= deadline,
                None => pause_requested || !play.hurry.on() && now - last >= seconds * tango_core::game::TIME_RATE,
            };
            if due {
                last = now;
                pause_requested = false;
                // Freeze one coherent frame before releasing the simulation.
                let save = Save::capture(&play, &rig);
                let target = path.clone();
                match std::thread::Builder::new().spawn(move || save.write(&target, managed)) {
                    Ok(task) => pending = Some(task),
                    Err(e) => retry = report(Err(e.to_string()), &path, time.elapsed_secs_f64()),
                }
            }
        }
        if play.menu.save_failed != retry.is_some() {
            play.menu.save_failed = retry.is_some();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Saves from before the driving view kept its own heading (December 2026).
    #[test]
    fn an_older_view_still_opens() {
        let rig = "(yaw:1.5,focus:(10.0,2.0,30.0),steady:1.0,tow:0.0,rider:0.0,free_eye:(1.0,2.0,3.0),free_yaw:0.5,free_pitch:-0.25)";
        let rig: Rig = ron::from_str(rig).unwrap();
        assert_eq!((rig.free_eye, rig.free_yaw, rig.free_pitch), (Vec3::new(1.0, 2.0, 3.0), 0.5, -0.25));
        let chase: Chase = ron::from_str("(held:false,orbit:(0.25,0.5),distance:4.0,extension:1.0)").unwrap();
        assert_eq!((chase.orbit.x, chase.orbit.y, chase.distance), (0.25, 0.5, 4.0));
    }
}
