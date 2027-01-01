// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Island checkpoints. `slots` and `shelf` say which.
use crate::{CamMode, Game, Play, camera::Rig, mount::Mount};
use crate::shelf::Next;
use bevy::prelude::*;
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::Path;
use tango_core::chase::Chase;
use tango_core::game::save::{Checkpoint, Failure, Records, Resume, records};

// The lens filters and director's current shot belong to this session,
// independently of the simulation. Never restore pressed buttons.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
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
    pub fn capture(play: &Play, rig: &Rig) -> Self {
        Session {
            mode: play.cam,
            rig: rig.clone(),
            mount: play.mount.clone(),
            chase: play.chase.clone(),
            glance: play.glance,
            cinema: play.cinema.clone(),
            folded: play.chart.folded,
            clock: play.game.clock,
        }
    }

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
            folded: false, clock: game.clock,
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

// Hold on to the bytes we actually migrated until we know which slot
// will be overwritten. A temporary visit never writes to its source.
pub struct Loaded {
    pub island: crate::slots::Island,
    original: Option<Vec<u8>>,
}

impl Loaded {
    pub fn preserve(&self, slot: &crate::slots::Slot) -> Result<Option<std::path::PathBuf>, String> {
        let Some(bytes) = &self.original else { return Ok(None) };
        let path = before(Path::new(&slot.path));
        store(&path, bytes).map_err(|e| format!("Cannot keep a copy at {}: {e}", path.display()))?;
        Ok(Some(path))
    }
}

pub fn open(path: &Path) -> Result<Option<(Game, Session)>, String> {
    Ok(read(path)?.map(|loaded| loaded.island))
}

pub fn read(path: &Path) -> Result<Option<Loaded>, String> {
    let file = match fs::read(path) {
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
    decode(records(&file).map_err(Failure::message)?).map(Some)
}

fn decode(records: Records<'_>) -> Result<Loaded, String> {
    let written = records.view;
    let (game, how) = records.island.reopen()?;
    let mut session = ron::from_str::<Session>(written).unwrap_or_else(|_| {
        let mode = match written {
            "mount" => CamMode::Mount,
            "cinema" => CamMode::Cinema,
            _ => ron::from_str::<Glimpse>(written).map_or(CamMode::Chase, |g| g.mode),
        };
        Session::fresh(&game, mode)
    });
    if how == Resume::Migrated {
        // Whoever was in the picture is somewhere else, and may have another number.
        session.cinema = (session.mode == CamMode::Cinema).then(|| tango_core::cinema::Director::new(&game));
    }
    Ok(Loaded { island: (game, session), original: (how != Resume::Same).then(|| records.file.to_owned()) })
}

/// Choose the same checkpoint for browsing and playing. A lost view
/// costs only the camera. Only a lost island warrants rolling back.
fn managed<T>(path: &Path, read: impl Fn(Records<'_>) -> Result<T, String>) -> Result<(T, bool), String> {
    let why = match fs::read(path) {
        Ok(bytes) => match records(&bytes) {
            Ok(pair) => return read(pair).map(|value| (value, false)),
            Err(Failure::Lost(why)) => why.to_owned(),
            Err(Failure::Unknown(why)) => return Err(why.into()),
        },
        Err(e) if e.kind() == ErrorKind::NotFound && !path.is_symlink() => "it is gone".into(),
        Err(e) => return Err(e.to_string()),
    };
    let copy = previous(path);
    if !copy.symlink_metadata().is_ok_and(|m| m.is_file()) {
        return Err(why);
    }
    let bytes = fs::read(copy).map_err(|e| e.to_string())?;
    read(records(&bytes).map_err(Failure::message)?).map(|value| (value, true))
}

pub fn resume(path: &Path) -> Result<(Loaded, bool), String> {
    managed(path, decode)
}

pub fn clock(path: &Path) -> Option<f64> {
    managed(path, |records| {
        if let Ok(glimpse) = ron::from_str::<Glimpse>(records.view)
            && glimpse.clock.is_finite()
        {
            return Ok(glimpse.clock);
        }
        records.island.clock().ok_or_else(|| "missing island time".into())
    }).ok().map(|(time, _)| time)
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
        if let Some(original) = &play.menu.original {
            return Self { island: Checkpoint::capture(&original.game), session: original.session.clone() };
        }
        let session = Session::capture(play, rig);
        Self { island: Checkpoint::capture(&play.game), session }
    }

    fn write(self, path: &str, managed: bool) -> Result<(), String> {
        let data = self.island.with_view(&self.session)?;
        let path = Path::new(path);
        if managed {
            // Never rotate a damaged primary over the copy we just resumed.
            // Pausing and immediately quitting can save the very same frame.
            match fs::read(path) {
                Ok(old) if old == data.as_bytes() => return Ok(()),
                Ok(old) => match records(&old) {
                    Ok(record) if !record.repaired => store(&previous(path), &old)?,
                    Ok(_) | Err(Failure::Lost(_)) => {}
                    Err(Failure::Unknown(why)) => return Err(format!("Leaving unfamiliar save untouched: {why}")),
                },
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

struct WriteTask {
    worker: std::thread::JoinHandle<Result<(), String>>,
    leaving: bool,
}

// Keep the actual window alive for recovery. AppExit is already too late
// to cancel a close. Captures and passing visits keep Bevy's normal policy.
pub fn protect_window(app: &mut App, windows: &mut WindowPlugin) {
    windows.close_when_requested = false;
    app.add_systems(PreUpdate, request_quit);
}

fn request_quit(
    mut requests: MessageReader<bevy::window::WindowCloseRequested>,
    primary: Query<(), With<bevy::window::PrimaryWindow>>,
    mut play: ResMut<Play>,
) {
    if requests.read().any(|event| primary.contains(event.window)) && play.menu.leave.is_none() {
        play.chart.put_away();
        play.workshop = None;
        play.paused = true;
        play.menu.leave = Some(Next::Quit);
    }
}

// Use app time for retries so a paused island can recover too.
fn report(result: Result<(), String>, path: &str, elapsed: f64) -> Option<f64> {
    result.err().map(|why| {
        eprintln!("Could not save island to {path}: {why}");
        elapsed + 5.0
    })
}

// Passing visits have no writer to wait for. Give the menu a few
// frames to show the request.
fn leaving(play: Res<Play>, mut frames: Local<u32>) -> Option<Next> {
    let next = play.menu.leave.as_ref()?;
    *frames = (*frames + 1) % 4;
    (*frames == 0).then(|| next.clone())
}

fn finish(In(next): In<Option<Next>>, mut exit: MessageWriter<AppExit>) {
    if let Some(next) = next {
        if let Ok(mut then) = crate::THEN.lock() {
            *then = next;
        }
        exit.write(AppExit::Success);
    }
}

pub fn passing(app: &mut App) {
    app.add_systems(Last, leaving.pipe(finish));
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
    let checkpoint = move |time: Res<Time>, mut exit: MessageReader<AppExit>, mut play: ResMut<Play>, rig: Res<Rig>| {
        let forced = exit.read().any(|event| matches!(event, AppExit::Success));
        let now = play.menu.original.as_deref().map_or(play.game.clock, |original| original.game.clock);
        pause_requested |= play.paused && now > last;

        // A requested exit can wait for the writer without blocking the
        // window. Only an irrevocable AppExit needs to drain it synchronously.
        if let Some(task) = &pending {
            if !forced && !task.worker.is_finished() {
                return None;
            }
            let task = pending.take().unwrap();
            let result = task.worker.join().unwrap_or_else(|_| Err("save thread stopped".into()));
            retry = report(result, &path, time.elapsed_secs_f64());
            if task.leaving && !forced {
                if retry.is_none() {
                    return play.menu.leave.clone();
                }
                play.menu.failed_to_leave();
                return None;
            }
        }
        let leaving = play.menu.leave.is_some();
        if play.menu.untouched() {
            // Nobody has begun to play, or it is being thrown away.
            (last, pause_requested, retry) = (now, false, None);
            return play.menu.leave.clone();
        } else if forced {
            retry = report(Save::capture(&play, &rig).write(&path, managed), &path, time.elapsed_secs_f64());
        } else {
            let due = match retry {
                Some(deadline) => time.elapsed_secs_f64() >= deadline,
                None => pause_requested || !play.hurry.on() && now - last >= seconds * tango_core::game::TIME_RATE,
            };
            if leaving || due {
                last = now;
                pause_requested = false;
                let save = Save::capture(&play, &rig);
                let target = path.clone();
                match std::thread::Builder::new().spawn(move || save.write(&target, managed)) {
                    Ok(worker) => pending = Some(WriteTask { worker, leaving }),
                    Err(e) => {
                        retry = report(Err(e.to_string()), &path, time.elapsed_secs_f64());
                        play.menu.failed_to_leave();
                    }
                }
            }
        }
        if play.menu.save_failed && retry.is_none() {
            play.menu.saved();
        }
        if play.menu.save_failed != retry.is_some() {
            play.menu.save_failed = retry.is_some();
        }
        None
    };
    app.add_systems(Last, checkpoint.pipe(finish));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_stock_keeps_the_shot_and_the_original_file() {
        use tango_core::cinema::Subject;
        let mut game = crate::test_island::new_game();
        game.items.retain(|it| it.tag != "duck");
        let mut session = Session::fresh(&game, CamMode::Cinema);
        session.cinema.as_mut().unwrap().follow(Subject::Person(0));
        let saved = Checkpoint::capture(&game).with_view(&session).unwrap();
        let loaded = decode(records(saved.as_bytes()).map_err(Failure::message).unwrap()).unwrap();
        assert_eq!(loaded.original.as_deref(), Some(saved.as_bytes()));
        let (game, session) = loaded.island;
        let director = session.cinema.as_ref().unwrap();
        assert!(director.pinned && director.subject == Subject::Person(0));
        let next = Checkpoint::capture(&game).with_view(&session).unwrap();
        assert!(decode(records(next.as_bytes()).map_err(Failure::message).unwrap()).unwrap().original.is_none());
    }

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
