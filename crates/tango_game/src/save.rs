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
use tango_core::game::save::{CheckError, CheckedIsland, Checkpoint};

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
    let (game, exactly) = records.island.reopen()?;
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
    }
    Ok(Loaded { island: (game, session), original: (!exactly).then(|| records.file.to_owned()) })
}

const VIEW: &str = "View 1 ";

fn checked_payload(payload: &[u8]) -> Option<&str> {
    let (check, view) = std::str::from_utf8(payload).ok()?.split_once(' ')?;
    (check == format!("{:08x}", crc32fast::hash(view.as_bytes()))).then_some(view)
}

struct Records<'a> {
    file: &'a [u8],
    view: &'a str,
    island: CheckedIsland<'a>,
    repaired: bool,
}

// Only definite damage to a known format warrants a rollback.
enum Failure {
    Lost(&'static str),
    Unknown(&'static str),
}

impl Failure {
    fn message(self) -> &'static str {
        match self {
            Self::Lost(why) | Self::Unknown(why) => why,
        }
    }
}

fn records(file: &[u8]) -> Result<Records<'_>, Failure> {
    use Failure::{Lost, Unknown};

    // A newline can even land inside the label. Require an intact v1
    // payload and island before treating a near match as a lost view.
    if let Some((label, rest)) = file.split_at_checked(VIEW.len())
        && label != VIEW.as_bytes()
        && label.iter().zip(VIEW.as_bytes()).filter(|(a, b)| a != b).count() == 1
        && label[5] == b'1'
        && let Some(end) = rest.iter().position(|&b| b == b'\n')
        && checked_payload(&rest[..end]).is_some()
        && let Ok(island) = CheckedIsland::check(&rest[end + 1..])
    {
        return Ok(Records { file, view: "drive", island, repaired: true });
    }
    let Some(end) = file.iter().position(|&b| b == b'\n') else {
        return Err(if VIEW.as_bytes().starts_with(file) || file.starts_with(VIEW.as_bytes()) {
            Lost("missing session header")
        } else {
            Unknown("missing session header")
        });
    };
    let header = &file[..end];
    let data = &file[end + 1..];
    let Some(payload) = header.strip_prefix(VIEW.as_bytes()) else {
        // The earliest sessions were a single word, without a checksum.
        let view = match header {
            b"drive" => "drive",
            b"mount" => "mount",
            b"cinema" => "cinema",
            _ => return Err(Unknown("unrecognized session")),
        };
        let island = CheckedIsland::check(data).map_err(|e| Unknown(e.message()))?;
        return Ok(Records { file, view, island, repaired: false });
    };
    let view = checked_payload(payload);
    match CheckedIsland::check(data) {
        Ok(island) => Ok(Records { file, view: view.unwrap_or("drive"), island, repaired: view.is_none() }),
        Err(error) => {
            if let Some(view) = view {
                if let Some(island) = CheckedIsland::recover_frame(data) {
                    return Ok(Records { file, view, island, repaired: true });
                }
            } else {
                // A stray or missing newline in the view can put the first
                // line break on either side of the true boundary.
                const START: &[u8] = b"Tango island ";
                if !data.starts_with(START)
                    && let Some(at) = file.windows(START.len()).position(|part| part == START)
                    && let Ok(island) = CheckedIsland::check(&file[at..])
                {
                    return Ok(Records { file, view: "drive", island, repaired: true });
                }
            }
            Err(match error {
                CheckError::Foreign => Unknown(error.message()),
                _ => Lost(error.message()),
            })
        }
    }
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
        let now = play.game.clock;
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
    fn only_known_views_can_be_reset() {
        let view = "(mode:Mount,clock:321.0)";
        let island = "Tango island 36\n00000000\n";
        let file = format!("View 1 {:08x} {view}\n{island}", crc32fast::hash(view.as_bytes()));
        assert!(!records(file.as_bytes()).ok().unwrap().repaired, "older island number");
        assert_eq!(records(file.as_bytes()).ok().unwrap().view, view);
        let broken = file.replace("321", "123");
        assert_eq!(records(broken.as_bytes()).ok().unwrap().view, "drive");
        assert_eq!(records(format!("cinema\n{island}").as_bytes()).ok().unwrap().view, "cinema");
        for version in ["2", "10", "X"] {
            let other = file.replace("View 1", &format!("View {version}"));
            assert!(matches!(records(other.as_bytes()), Err(Failure::Unknown(_))));
        }
    }

    #[test]
    fn distinguish_interrupted_writes_from_recoverable_headers() {
        let view = "(mode:Mount,clock:321.0)";
        let header = format!("View 1 {:08x} {view}", crc32fast::hash(view.as_bytes()));
        let body = "island •";
        let file = format!("{header}\nTango island 37\n{:08x}\n{body}", crc32fast::hash(body.as_bytes()));
        let bytes = file.as_bytes();
        for cut in 0..bytes.len() {
            assert!(matches!(records(&bytes[..cut]), Err(Failure::Lost(_))), "cut at {cut}");
        }
        let foreign = format!("{header}\nSomething else\n");
        assert!(matches!(records(foreign.as_bytes()), Err(Failure::Unknown(_))));
        assert!(matches!(records(b"View 2 future"), Err(Failure::Unknown(_))));

        let separator = bytes.len() - body.len() - 1;
        for i in (0..separator - 8).chain([separator]) {
            if i == 5 { continue; } // An unknown camera version must stay unknown.
            for bad in [0xff, b'\n'] {
                if bytes[i] == bad { continue; }
                let mut broken = bytes.to_vec();
                broken[i] = bad;
                let record = records(&broken).unwrap_or_else(|_| panic!("byte {i} replaced by {bad}"));
                assert!(record.repaired);
                assert_eq!(record.view, if i <= header.len() { "drive" } else { view });
            }
        }
        for i in separator - 8..separator {
            let mut broken = bytes.to_vec();
            broken[i] = 0xff;
            assert!(matches!(records(&broken), Err(Failure::Lost(_))));
        }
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
