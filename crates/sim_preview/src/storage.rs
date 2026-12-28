// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! One disk slot per session. The simulation owns the format and migrations.
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use tango_core::game::Game;

pub struct Slot {
    path: PathBuf,
    protected: bool,
}

impl Slot {
    pub fn new(dir: PathBuf) -> Self {
        Self { path: dir.join("save.json"), protected: false }
    }

    pub fn player() -> Option<Self> {
        std::env::var_os("TANGO_SAVE_DIR")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".isle-of-tango/tango2")))
            .map(Self::new)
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

    pub fn save(&self, game: &Game) -> Result<(), String> {
        if self.protected {
            return Err("Existing save protected. Retry Load or restart with --new.".into());
        }
        replace(&self.path, |file| file.write_all(game.save().as_bytes())).map_err(|e| e.to_string())
    }
}

// Stage beside the destination so the final rename stays on one filesystem.
// Never truncate the last good save, even on a short write or failed sync.
fn replace(path: &Path, write: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<()> {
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
        for bad in [b"{".as_slice(), &[0xff]] {
            fs::write(&slot.path, bad).unwrap();
            assert!(slot.load(&mut game).is_err());
            assert_eq!(game.clock, clock + 60.0);
            assert!(slot.save(&game).is_err());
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
    fn window_close_waits_for_a_successful_save() {
        use crate::play::leave;
        use crate::{Panel, Play};
        use bevy::prelude::*;
        use bevy::window::WindowCloseRequested;

        let dir = scratch("close");
        let path = dir.join("save.json");
        fs::write(&path, "broken").unwrap();
        let mut play = Play::new(Game::new(42), Some(Slot::new(dir.clone())), false);
        play.load(true);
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
        play.load(false);
        assert!(play.storage_error.is_none());
        play.game.clock += 60.0;
        let expected = play.game.save();
        close(&mut app);
        assert!(matches!(app.should_exit(), Some(AppExit::Success)));
        assert_eq!(fs::read_to_string(path).unwrap(), expected);
        fs::remove_dir_all(dir).unwrap();
    }
}
