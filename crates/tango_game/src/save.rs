// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Island checkpoints. `slots` and `shelf` say which.
use crate::{CamMode, Game, Play, camera::Rig, mount::Mount};
use crate::shelf::Next;
use bevy::prelude::*;
use std::borrow::Cow;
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
    decode(&file).map(Some)
}

fn decode(file: &[u8]) -> Result<Loaded, String> {
    let (header, data) = records(file).ok_or("missing session header")?;
    let written = session_view(header).ok_or("unrecognized session")?;
    let (game, exactly) = reopen(std::str::from_utf8(&data).map_err(|_| "damaged island save")?)?;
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
    Ok(Loaded { island: (game, session), original: (!exactly).then(|| file.to_owned()) })
}

const VIEW: &str = "View 1 ";

fn checked_view(header: &[u8]) -> Option<&str> {
    checked_payload(header.strip_prefix(VIEW.as_bytes())?)
}

fn checked_payload(payload: &[u8]) -> Option<&str> {
    let (check, view) = std::str::from_utf8(payload).ok()?.split_once(' ')?;
    (check == format!("{:08x}", crc32fast::hash(view.as_bytes()))).then_some(view)
}

// The first sessions were a single word. A damaged view can safely
// resume as "drive", but leave unknown and future formats alone.
fn session_view(header: &[u8]) -> Option<&str> {
    match header {
        b"drive" | b"mount" | b"cinema" => std::str::from_utf8(header).ok(),
        _ if header.starts_with(VIEW.as_bytes()) => Some(checked_view(header).unwrap_or("drive")),
        _ => None,
    }
}

// A stray newline in the view, or a lost separator, can put the first
// line break on either side of the true boundary. Only resynchronise a
// known, broken view, and only against an independently verified island.
fn records(bytes: &[u8]) -> Option<(&[u8], Cow<'_, [u8]>)> {
    // A newline can even land inside the label. Require an intact v1
    // payload and island before treating a near match as a lost view.
    if let Some((label, rest)) = bytes.split_at_checked(VIEW.len())
        && label != VIEW.as_bytes()
        && label.iter().zip(VIEW.as_bytes()).filter(|(a, b)| a != b).count() == 1
        && label[5] == b'1'
        && let Some(end) = rest.iter().position(|&b| b == b'\n')
        && checked_payload(&rest[..end]).is_some()
        && checked_body(&rest[end + 1..]).is_ok()
    {
        return Some((VIEW.as_bytes(), Cow::Borrowed(&rest[end + 1..])));
    }
    let mut lines = bytes.splitn(2, |&b| b == b'\n');
    let header = lines.next()?;
    let island = lines.next()?;
    const START: &[u8] = b"Tango island ";
    if header.starts_with(VIEW.as_bytes())
        && !island.starts_with(START)
        && checked_view(header).is_none()
        && let Some(at) = bytes.windows(START.len()).position(|part| part == START)
        && checked_body(&bytes[at..]).is_ok()
    {
        return Some((header, Cow::Borrowed(&bytes[at..])));
    }
    if header.starts_with(VIEW.as_bytes())
        && let Some(repaired) = tango_core::game::save::repair_frame(island)
        && checked_view(header).is_some()
    {
        return Some((header, Cow::Owned(repaired)));
    }
    Some((header, Cow::Borrowed(island)))
}

/// Choose the same checkpoint for browsing and playing. A lost view
/// costs only the camera. Only a lost island warrants rolling back.
fn managed<T>(path: &Path, read: impl Fn(&[u8]) -> Result<T, String>) -> Result<(T, bool), String> {
    let why = match fs::read(path) {
        Ok(bytes) => match read(&bytes) {
            Ok(value) => return Ok((value, false)),
            Err(why) if matches!(damage(&bytes), Damage::Island) => why,
            Err(why) => return Err(why),
        },
        Err(e) if e.kind() == ErrorKind::NotFound && !path.is_symlink() => "it is gone".into(),
        Err(e) => return Err(e.to_string()),
    };
    let copy = previous(path);
    if !copy.symlink_metadata().is_ok_and(|m| m.is_file()) {
        return Err(why);
    }
    let bytes = fs::read(copy).map_err(|e| e.to_string())?;
    read(&bytes).map(|value| (value, true))
}

pub fn resume(path: &Path) -> Result<(Loaded, bool), String> {
    managed(path, decode)
}

pub fn clock(path: &Path) -> Option<f64> {
    managed(path, |bytes| peek(bytes).ok_or_else(|| "missing island time".into())).ok().map(|(time, _)| time)
}

/// Check the simulation before trusting the camera's copy of its time.
fn peek(bytes: &[u8]) -> Option<f64> {
    let (header, island) = records(bytes)?;
    let view = session_view(header)?;
    if let Ok(glimpse) = ron::from_str::<Glimpse>(view)
        && glimpse.clock.is_finite()
    {
        checked_body(&island).ok()?;
        return Some(glimpse.clock);
    }
    tango_core::game::save::island_clock(&island)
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
enum Damage { None, View, Frame, Island }

pub fn damaged(bytes: &[u8]) -> bool {
    !matches!(damage(bytes), Damage::None)
}

fn damage(bytes: &[u8]) -> Damage {
    let Some((header, island)) = records(bytes) else {
        return if VIEW.as_bytes().starts_with(bytes) || bytes.starts_with(VIEW.as_bytes()) {
            Damage::Island
        } else {
            Damage::None
        };
    };
    if !header.starts_with(VIEW.as_bytes()) {
        return Damage::None;
    }
    if matches!(island, Cow::Owned(_)) {
        return Damage::Frame;
    }
    match checked_body(&island) {
        Err(CheckError::Incomplete | CheckError::Damaged) => Damage::Island,
        Ok(_) if checked_view(header).is_none() => Damage::View,
        Ok(_) | Err(CheckError::Foreign) => Damage::None,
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

// Give the menu a few frames to show the request. Only publish the next
// island and signal exit once the final checkpoint has succeeded.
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
    let checkpoint = move |In(next): In<Option<Next>>, time: Res<Time>, mut exit: MessageReader<AppExit>, mut play: ResMut<Play>, rig: Res<Rig>| {
        let closing = exit.read().any(|event| matches!(event, AppExit::Success)) || next.is_some();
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
        if play.menu.save_failed && retry.is_none() {
            play.menu.saved();
        }
        if play.menu.save_failed != retry.is_some() {
            play.menu.save_failed = retry.is_some();
        }
        if retry.is_some() && let Some(next) = next {
            // Keep the drive paused and the menu usable during retries.
            play.menu.failed_to_leave(next);
            return None;
        }
        next
    };
    app.add_systems(Last, leaving.pipe(checkpoint).pipe(finish));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_views_can_be_reset() {
        let view = "(mode:Mount,clock:321.0)";
        let header = format!("View 1 {:08x} {view}", crc32fast::hash(view.as_bytes()));
        assert_eq!(session_view(header.as_bytes()), Some(view));
        let damaged = header.replace("321", "123");
        assert_eq!(session_view(damaged.as_bytes()), Some("drive"));
        assert_eq!(session_view(header.replace("View 1", "View 2").as_bytes()), None);
        assert_eq!(session_view(b"cinema"), Some("cinema"));
    }

    #[test]
    fn a_matching_checksum_does_not_make_an_unknown_view_ours() {
        let view = "(mode:Mount,clock:321.0)";
        let island = "Tango island 36\n00000000\n";
        let file = format!("View 1 {:08x} {view}\n{island}", crc32fast::hash(view.as_bytes()));
        assert!(!damaged(file.as_bytes()), "older island number");
        for version in ["2", "10", "X"] {
            let other = file.replace("View 1", &format!("View {version}"));
            assert_eq!(peek(other.as_bytes()), None);
            assert!(!damaged(other.as_bytes()));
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
