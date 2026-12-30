// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The original save stays in place. Additional games get numbered folders. The simulation owns the format.
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use tango_core::game::Game;

/// Only the session that created an empty directory may give it back.
/// Once a save exists the directory stays with the file until deletion.
struct Reservation(PathBuf);

impl Drop for Reservation {
    fn drop(&mut self) {
        // Never remove contents, even after a failed save.
        let _ = fs::remove_dir(&self.0);
    }
}

// Join even on shutdown, before giving up the slot reservation.
#[derive(Default)]
struct Pending {
    clock: f64,
    worker: Option<std::thread::JoinHandle<Result<(), String>>>,
}

impl Drop for Pending {
    fn drop(&mut self) {
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

pub struct Slot {
    pending: Pending,
    reservation: Option<Reservation>,
    path: PathBuf,
    pub number: u32,
    pub protected: bool,
}

impl Slot {
    pub fn new(dir: PathBuf) -> Self {
        Self { path: dir.join("save.json"), number: 1, protected: false, reservation: None, pending: Pending::default() }
    }

    pub fn player() -> Option<Self> {
        std::env::var_os("TANGO_SAVE_DIR")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".isle-of-tango/tango2")))
            .or_else(|| std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join(".isle-of-tango/tango2")))
            .map(Self::new)
    }

    /// The folder every game is under.
    pub fn root(&self) -> &Path {
        let dir = self.path.parent().unwrap();
        if self.number == 1 { dir } else { dir.parent().unwrap() }
    }

    fn numbered(&self, number: u32) -> Self {
        let mut dir = self.root().to_owned();
        if number > 1 {
            dir.push(format!("game-{number}"));
        }
        Self { number, ..Self::new(dir) }
    }

    pub fn current(&self) -> io::Result<Self> {
        match fs::read_to_string(self.root().join("current-game")) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(self.numbered(1)),
            text => {
                let number = text?.trim().parse::<u32>().ok().filter(|n| *n > 0)
                    .ok_or_else(|| io::Error::other("invalid current game number"))?;
                Ok(self.numbered(number))
            }
        }
    }

    /// Every saved game, the latest first.
    pub fn games(&self) -> io::Result<Vec<Saved>> {
        let mut numbers = Vec::new();
        if self.numbered(1).path.try_exists()? { numbers.push(1); }
        let entries = match fs::read_dir(self.root()) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            result => result?,
        };
        for entry in entries {
            let entry = entry?;
            if let Some(n) = entry.file_name().to_string_lossy().strip_prefix("game-")
                .and_then(|name| name.parse::<u32>().ok())
                && n > 1 && entry.file_name() == format!("game-{n}").as_str()
                && entry.file_type()?.is_dir() && entry.path().join("save.json").try_exists()?
            {
                numbers.push(n);
            }
        }
        let mut games: Vec<Saved> = numbers.into_iter().map(|n| Saved::read(n, &self.numbered(n).path)).collect();
        games.sort_by_key(|g| (std::cmp::Reverse(g.written), g.number));
        Ok(games)
    }

    /// Make this the game to continue.
    fn select(&self) -> io::Result<()> {
        replace(&self.root().join("current-game"), |file| writeln!(file, "{}", self.number))
    }

    /// Claim a number without reading any other island. The original
    /// save lives at the root, so game-1 is only a temporary reservation.
    pub fn another(&self) -> io::Result<Self> {
        fs::create_dir_all(self.root())?;
        for number in 1..=u32::MAX {
            let dir = self.root().join(format!("game-{number}"));
            match fs::create_dir(&dir) {
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                result => result?,
            }
            let reservation = Reservation(dir);
            let mut next = self.numbered(number);
            // Check under the reservation. A previous holder could have
            // finished saving just before we claimed the directory.
            if number == 1 {
                match next.path.symlink_metadata() {
                    Ok(_) => continue, // Includes dangling links.
                    Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                    Err(e) => return Err(e),
                }
            }
            next.reservation = Some(reservation);
            return Ok(next);
        }
        Err(io::Error::other("no free game number"))
    }

    pub fn open(&self, number: u32, game: &mut Game) -> Result<Self, String> {
        let mut slot = self.numbered(number);
        if !slot.load(game)? {
            return Err("Save missing".into());
        }
        slot.select().map_err(|e| e.to_string())?;
        Ok(slot)
    }

    /// Remove one saved game for good. If it was the one to continue, the
    /// latest of the others is from now on.
    pub fn delete(&self, number: u32) -> io::Result<()> {
        let gone = self.numbered(number);
        fs::remove_file(&gone.path)?;
        if number > 1 {
            let _ = fs::remove_dir(gone.path.parent().unwrap());
        }
        if self.current().is_ok_and(|current| current.number != number) {
            return Ok(());
        }
        let next = self.games()?.first().map_or(1, |g| g.number);
        self.numbered(next).select()
    }

    /// An absent first save is normal. Only a successful retry unlocks a
    /// rejected save, even if the file goes missing during a repair.
    pub fn load(&mut self, game: &mut Game) -> Result<bool, String> {
        let text = match fs::read_to_string(&self.path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound && !self.path.is_symlink() => return Ok(false),
            result => result,
        };
        self.protected = true;
        game.load(&text.map_err(|e| e.to_string())?)?;
        self.protected = false;
        Ok(true)
    }

    fn writable(&self) -> Result<(), String> {
        if self.protected {
            return Err("Existing save protected. Retry Load or start a new game.".into());
        }
        if self.pending.worker.is_some() {
            return Err("Save in progress".into());
        }
        Ok(())
    }

    fn write(&self, text: String) -> Result<(), String> {
        replace(&self.path, |file| file.write_all(text.as_bytes())).map_err(|e| e.to_string())?;
        self.select().map_err(|e| e.to_string())
    }

    pub fn save(&mut self, game: &Game) -> Result<(), String> {
        self.writable()?;
        self.write(game.save())?;
        self.reservation = None;
        Ok(())
    }

    pub fn quicksave(&mut self, game: &Game) -> Result<(), String> {
        self.writable()?;
        let target = self.numbered(self.number);
        let encode = game.deferred_save();
        let worker = std::thread::Builder::new().name("quicksave".into())
            .spawn(move || target.write(encode())).map_err(|e| e.to_string())?;
        self.pending = Pending { clock: game.clock, worker: Some(worker) };
        Ok(())
    }

    /// Poll while driving. Join before another operation can read or
    /// replace this save, or change which game is selected.
    pub fn finish(&mut self, wait: bool) -> Option<(f64, Result<(), String>)> {
        if !wait && !self.pending.worker.as_ref()?.is_finished() {
            return None;
        }
        let worker = self.pending.worker.take()?;
        let result = worker.join().unwrap_or_else(|_| Err("Save worker stopped".into()));
        if result.is_ok() {
            self.reservation = None;
        }
        Some((self.pending.clock, result))
    }
}

/// One line of the list of saved games.
pub struct Saved {
    pub number: u32,
    written: Option<SystemTime>,
    /// The island's clock when it was saved, s.
    clock: Option<f64>,
}

impl Saved {
    /// Only the top of the file, where the clock is, gets read: a long
    /// history makes a whole island expensive to deserialize.
    fn read(number: u32, path: &Path) -> Self {
        let mut top = Vec::new();
        if let Ok(file) = File::open(path) {
            let _ = file.take(200).read_to_end(&mut top);
        }
        let top = String::from_utf8_lossy(&top);
        let clock = top.split_once("\"clock\":").and_then(|(_, rest)| rest.split(',').next()?.trim().parse().ok());
        Self { number, written: fs::metadata(path).and_then(|m| m.modified()).ok(), clock }
    }

    /// The island day it had got to, and how long ago that was here.
    pub fn about(&self) -> String {
        let day = self.clock.map(island_time);
        let ago = self.written.and_then(|t| t.elapsed().ok()).map(|t| match t.as_secs() {
            0..60 => "just now".into(),
            s @ 60..3600 => format!("{} min ago", s / 60),
            s @ 3600..86400 => format!("{} h ago", s / 3600),
            s => format!("{} d ago", s / 86400),
        });
        day.into_iter().chain(ago).collect::<Vec<_>>().join("  \u{b7}  ")
    }
}

pub fn island_time(clock: f64) -> String {
    let minutes = (clock / 60.0) as u64;
    format!("day {}, {:02}:{:02}", minutes / 1440, minutes / 60 % 24, minutes % 60)
}

// Stage beside the destination so the final rename stays on one filesystem.
// Never truncate the last good save, even on a short write or failed sync.
pub fn replace(path: &Path, write: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<()> {
    fs::create_dir_all(path.parent().unwrap())?;
    let mut attempt = 0;
    let (temp, mut file) = loop {
        let temp = path.with_extension(format!("{}.{}.tmp", std::process::id(), attempt));
        match File::create_new(&temp) {
            Ok(file) => break (temp, file),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => attempt += 1,
            Err(e) => return Err(e),
        }
    };
    let result = write(&mut file).and_then(|_| file.sync_all());
    drop(file);
    let result = result.and_then(|_| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tango-{name}-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        dir
    }

    #[test]
    fn short_write_preserves_previous_save() {
        let dir = scratch("short");
        let path = dir.join("save.json");
        fs::write(&path, "previous").unwrap();
        let failed = replace(&path, |file| {
            file.write_all(b"partial")?;
            Err(io::Error::other("disk full"))
        });
        assert!(failed.is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "previous");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn rejected_save_survives_until_successful_retry() {
        let dir = scratch("retry");
        let mut slot = Slot::new(dir.clone());
        let mut game = Game::new(42);
        assert!(!slot.load(&mut game).unwrap());
        slot.save(&game).unwrap();
        let saved = fs::read(&slot.path).unwrap();
        let clock = game.clock;
        game.clock += 60.0;
        let old = br#"{"version":4,"jetty_battery":"Installed"}"#;
        for bad in [b"{".as_slice(), &[0xff], old] {
            fs::write(&slot.path, bad).unwrap();
            let error = slot.load(&mut game).unwrap_err();
            if bad == old {
                assert!(error.contains("Incompatible save version 4"), "{error}");
            }
            assert_eq!(game.clock, clock + 60.0);
            assert!(slot.save(&game).is_err());
            assert!(slot.quicksave(&game).is_err());
            assert_eq!(fs::read(&slot.path).unwrap(), bad);
        }
        fs::write(&slot.path, saved).unwrap();
        assert!(slot.load(&mut game).unwrap());
        assert_eq!(game.clock, clock);
        game.clock += 120.0;
        slot.save(&game).unwrap();
        assert!(Slot::new(dir.clone()).load(&mut game).unwrap());
        assert_eq!(game.clock, clock + 120.0);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn two_new_sessions_can_save_in_reverse_order() {
        let dir = scratch("simultaneous");
        let root = Slot::new(dir.clone());
        let mut first = root.another().unwrap();
        let mut second = root.another().unwrap();
        assert_eq!((first.number, second.number), (1, 2));
        assert!(root.games().unwrap().is_empty());
        let mut game = Game::new(42);
        let start = game.clock;
        second.save(&game).unwrap();
        assert_eq!(root.current().unwrap().number, 2);
        game.clock += 60.0;
        first.save(&game).unwrap();
        assert_eq!(root.current().unwrap().number, 1);
        assert_eq!(root.games().unwrap().len(), 2);
        root.open(2, &mut game).unwrap();
        assert_eq!(game.clock, start);
        root.open(1, &mut game).unwrap();
        assert_eq!(game.clock, start + 60.0);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_game_given_up_leaves_the_last_journey_current() {
        let dir = scratch("give-up");
        let root = Slot::new(dir.clone());
        let mut game = Game::new(42);
        drop(root.another().unwrap());
        let mut first = root.another().unwrap();
        assert_eq!(first.number, 1);
        first.save(&game).unwrap();
        assert!(!dir.join("game-1").exists());
        let second = first.another().unwrap();
        assert_eq!((second.number, first.current().unwrap().number), (2, 1));
        assert_eq!(first.games().unwrap().len(), 1);
        drop(second);
        assert!(!dir.join("game-2").exists());

        let mut second = first.another().unwrap();
        second.save(&game).unwrap();
        drop(second);
        assert_eq!(first.current().unwrap().number, 2, "a saved game is not given back");
        // A damaged save is left alone and does not become current.
        fs::write(&first.path, "damaged").unwrap();
        assert!(first.open(1, &mut game).is_err());
        assert_eq!(first.current().unwrap().number, 2);
        assert_eq!(fs::read_to_string(&first.path).unwrap(), "damaged");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn deleting_the_current_game_continues_the_latest_other() {
        let dir = scratch("delete");
        let mut first = Slot::new(dir.clone());
        let mut game = Game::new(42);
        first.save(&game).unwrap();
        let kept = fs::read(&first.path).unwrap();
        for number in [2, 3] {
            game.clock += 86400.0;
            let mut slot = first.another().unwrap();
            assert_eq!(slot.number, number);
            slot.save(&game).unwrap();
        }
        // Give the saves distinct times even on coarse filesystems.
        let now = SystemTime::now();
        for number in 1..=3 {
            let file = File::options().write(true).open(first.numbered(number).path).unwrap();
            file.set_modified(now - std::time::Duration::from_secs(10 * (3 - number as u64))).unwrap();
        }
        let listed = first.games().unwrap();
        assert_eq!(listed.iter().map(|g| g.number).collect::<Vec<_>>(), [3, 2, 1]);
        assert!(listed[0].about().starts_with("day 5, 12:20"), "{}", listed[0].about());
        first.delete(3).unwrap();
        assert_eq!(first.current().unwrap().number, 2);
        assert!(!dir.join("game-3").exists());
        first.numbered(1).select().unwrap();
        first.delete(2).unwrap();
        assert_eq!(first.current().unwrap().number, 1);
        assert_eq!(fs::read(&first.path).unwrap(), kept);
        first.delete(1).unwrap();
        assert!(first.games().unwrap().is_empty());
        assert_eq!(first.another().unwrap().number, 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn leaving_during_quicksave_preserves_only_the_requested_moment() {
        use crate::play::Exit;
        use crate::{Page, Play};
        let dir = scratch("quick-close");
        let slot = Slot::new(dir.clone()).another().unwrap();
        let mut play = Play::new(Game::new(42), Some(slot), false);
        let before = play.game.save();
        let clock = play.game.clock;
        play.quicksave();
        assert_eq!(play.saved, None);
        play.game.clock += 1.0;
        play.depart(Exit::Quit);
        assert_eq!(play.saved, Some(clock));
        assert!(matches!(play.page, Page::Leaving(Exit::Quit)));
        assert_eq!(fs::read_to_string(dir.join("save.json")).unwrap(), before);
        assert!(!dir.join("game-1").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn failed_quicksave_keeps_the_game_unsaved_and_can_be_retried() {
        use crate::Play;
        let dir = scratch("quick-retry");
        let path = dir.join("save.json");
        fs::create_dir(&path).unwrap();
        let mut play = Play::new(Game::new(42), Some(Slot::new(dir.clone())), false);
        play.quicksave();
        play.finish_save(true);
        assert!(play.unsaved() && play.storage_error.is_some());
        fs::remove_dir(&path).unwrap();
        play.quicksave();
        play.load();
        assert!(!play.unsaved() && play.storage_error.is_none());
        assert!(path.is_file());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn closing_the_window_asks_before_touching_the_save() {
        use crate::play::{Exit, leave};
        use crate::{Page, Panel, Play};
        use bevy::prelude::*;
        use bevy::window::WindowCloseRequested;

        let dir = scratch("ask");
        let path = dir.join("save.json");
        let mut play = Play::new(Game::new(42), Some(Slot::new(dir.clone())), false);
        assert!(play.save());
        let kept = fs::read(&path).unwrap();
        play.game.clock += 600.0;
        let mut app = App::new();
        app.add_message::<WindowCloseRequested>().insert_resource(play).add_systems(Update, leave);
        app.world_mut().write_message(WindowCloseRequested { window: Entity::PLACEHOLDER });
        app.update();
        assert!(app.should_exit().is_none());
        let mut play = app.world_mut().resource_mut::<Play>();
        assert!(play.paused && play.panel == Panel::Menu && matches!(play.page, Page::Leaving(Exit::Quit)));
        play.go(Exit::Quit);
        app.update();
        assert!(app.should_exit().is_some());
        assert_eq!(fs::read(&path).unwrap(), kept, "nothing was saved over");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn window_close_waits_for_a_successful_autosave() {
        use crate::play::leave;
        use crate::{Panel, Play};
        use bevy::prelude::*;
        use bevy::window::WindowCloseRequested;

        let dir = scratch("close");
        let path = dir.join("save.json");
        fs::write(&path, "broken").unwrap();
        let mut play = Play::new(Game::new(42), Some(Slot::new(dir.clone())), false);
        play.settings.autosave = true;
        play.load();
        assert!(play.storage_error.is_some());
        assert!(play.banner.is_none());

        let mut app = App::new();
        app.add_message::<WindowCloseRequested>()
            .insert_resource(play)
            .add_systems(Update, leave);
        let close = |app: &mut App| {
            app.world_mut().write_message(WindowCloseRequested { window: Entity::PLACEHOLDER });
            app.update();
        };
        close(&mut app);
        assert!(app.should_exit().is_none());
        assert_eq!(fs::read_to_string(&path).unwrap(), "broken");
        let mut play = app.world_mut().resource_mut::<Play>();
        assert!(play.paused && play.panel == Panel::Menu);
        fs::write(&path, play.game.save()).unwrap();
        play.load();
        assert!(play.storage_error.is_none());
        play.game.clock += 60.0;
        let expected = play.game.save();
        close(&mut app);
        assert!(matches!(app.should_exit(), Some(AppExit::Success)));
        assert_eq!(fs::read_to_string(path).unwrap(), expected);
        fs::remove_dir_all(dir).unwrap();
    }
}
