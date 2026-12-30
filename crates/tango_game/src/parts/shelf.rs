// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where the island is kept between one sitting and the next. It is put away
//! every minute, on pausing and on leaving, so there is nothing to remember
//! to do. What is in the file is `tango_core::save`; here is when and where.
//!
//! The last file but one is always there beside it. A file that cannot be
//! read is set aside under another name and never written over.

use crate::{CamMode, Play, Stage};
use bevy::prelude::*;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Instant;
use tango_core::game::Game;
use tango_core::save::{Desk, Saved};
use tango_core::world::World;

/// Seconds of play between one time and the next.
const EVERY: f32 = 60.0;

#[derive(Default)]
pub struct Shelf {
    /// Where it goes. Without one the sitting is a passing one.
    pub path: Option<PathBuf>,
    /// Seconds of play since it was last put away.
    since: f32,
    paused: bool,
    writing: Option<JoinHandle<Result<(), String>>>,
    /// When it was last safely there.
    pub kept: Option<Instant>,
    /// What went wrong, in a few words for the player.
    pub trouble: Option<String>,
    /// Something about how it was opened, until the player has seen it.
    pub news: Option<String>,
}

impl Shelf {
    pub fn at(path: Option<PathBuf>) -> Shelf {
        Shelf { path, ..Default::default() }
    }

    pub fn busy(&self) -> bool {
        self.writing.is_some()
    }

    /// See whether the one being written is done, or wait until it is.
    fn finish(&mut self, wait: bool) {
        if let Some(writing) = self.writing.take_if(|w| wait || w.is_finished()) {
            match writing.join().unwrap_or_else(|_| Err("something broke".into())) {
                Ok(()) => (self.kept, self.trouble) = (Some(Instant::now()), None),
                Err(why) => {
                    eprintln!("The island could not be saved: {why}");
                    self.trouble = Some(format!("Not saved: {why}"));
                }
            }
        }
    }
}

/// The player's own island of this number.
pub fn home(seed: u32) -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from).filter(|p| p.is_absolute());
    let folder = if cfg!(windows) {
        var("APPDATA")?
    } else if cfg!(target_os = "macos") {
        var("HOME")?.join("Library/Application Support")
    } else {
        var("XDG_DATA_HOME").or_else(|| Some(var("HOME")?.join(".local/share")))?
    };
    Some(folder.join("Isle of Tango 2").join(format!("island-{seed}.tango")))
}

fn beside(path: &Path, what: &str) -> PathBuf {
    let mut name = path.file_stem().unwrap_or_default().to_owned();
    name.push(format!("-{what}"));
    path.with_file_name(name).with_extension("tango")
}

/// Out of the way, under a name nothing else has.
pub fn set_aside(path: &Path) -> std::io::Result<PathBuf> {
    let to = (1..).map(|n| beside(path, &format!("aside-{n}"))).find(|p| !p.exists()).expect("numbers do not run out");
    std::fs::rename(path, &to)?;
    Ok(to)
}

/// Clear the way for a new island. The one before goes too, or it would be
/// taken for this one with its last file lost.
pub fn begin_again(path: &Path) -> std::io::Result<Vec<PathBuf>> {
    [beside(path, "before"), path.to_owned()].iter().filter(|p| p.exists()).map(|p| set_aside(p)).collect()
}

/// All of it or none of it: whatever happens on the way, the file there is a
/// whole one, or the one before is.
fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let put = || {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let part = beside(path, "part");
        let mut file = std::fs::File::create(&part)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        match std::fs::rename(path, beside(path, "before")) {
            Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        std::fs::rename(&part, path)
    };
    put().map_err(|e: std::io::Error| e.kind().to_string())
}

/// The island in this file, on this land. `None` if there has never been one.
/// With the island may come something the player ought to know.
pub fn open(path: &Path, world: &Arc<World>) -> Result<Option<(Game, Desk, Option<String>)>, String> {
    let mut trouble = None;
    for (file, before) in [(path.to_owned(), false), (beside(path, "before"), true)] {
        let bytes = match std::fs::read(&file) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(e) => return Err(e.kind().to_string()),
        };
        match Saved::read(&bytes).and_then(|saved| Ok((Game::resume(world.clone(), &saved)?, saved.desk))) {
            Ok((game, desk)) => return Ok(Some((game, desk, trouble.filter(|_| before)))),
            Err(why) => {
                let to = set_aside(&file).map_err(|e| e.kind().to_string())?;
                eprintln!("{} cannot be opened: {why}. It is now {}", file.display(), to.display());
                trouble.get_or_insert("The last save could not be read. This is the one before".to_owned());
            }
        }
    }
    if trouble.is_some() { Err("The save could not be read and is set aside. This is a new island".into()) } else { Ok(None) }
}

impl Play {
    fn packed(&self) -> Saved {
        let view = match self.cam {
            CamMode::Cinema => "cinema",
            CamMode::Mount => "mount",
            CamMode::Chase | CamMode::Free => "chase",
        };
        let chart = &self.chart;
        let desk = Desk { view: view.into(), flags: chart.stops.clone(), folded: chart.folded, finds_rover: chart.finds_rover };
        let mut saved = Saved::of(&self.game);
        saved.desk = desk;
        saved
    }

    /// Put it away without holding anything up.
    fn put_away(&mut self) {
        let Some(path) = self.shelf.path.clone().filter(|_| !self.shelf.busy()) else { return };
        let (saved, world) = (self.packed(), self.game.world.clone());
        self.shelf.since = 0.0;
        self.shelf.writing = Some(std::thread::spawn(move || write(&path, &saved.bytes(&world.marks))));
    }

    /// Put it away and see it done.
    pub fn put_away_now(&mut self) -> Result<(), String> {
        self.shelf.finish(true);
        self.put_away();
        self.shelf.finish(true);
        self.shelf.trouble.clone().map_or(Ok(()), Err)
    }

    /// Back to how it was when it was last put away.
    pub fn take_out(&mut self) -> Result<(), String> {
        self.shelf.finish(true);
        let path = self.shelf.path.clone().ok_or("nothing is kept of this one")?;
        let (game, desk, trouble) = open(&path, &self.game.world.clone())?.ok_or("nothing has been saved yet")?;
        self.game = game;
        self.shelf.news = trouble;
        self.sit_down(&desk);
        Ok(())
    }

    /// Everything as the player had it.
    pub fn sit_down(&mut self, desk: &Desk) {
        (self.cinema, self.shot, self.chomp) = (None, None, Default::default());
        self.mount.release();
        self.cam = if desk.view == "mount" { CamMode::Mount } else { CamMode::Chase };
        if desk.view == "cinema" {
            self.toggle_cinema();
        }
        (self.chart.folded, self.chart.finds_rover) = (desk.folded, desk.finds_rover);
        let world = self.game.world.clone();
        self.chart.plan(&world, desk.flags.iter().copied().filter(|f| f.is_finite()).take(12).collect());
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, mind.in_set(Stage::Report)).add_systems(Last, leave);
}

fn mind(mut play: ResMut<Play>) {
    if play.shelf.path.is_none() || play.still {
        return;
    }
    let (paused, going) = (play.paused, !play.paused && !play.waiting);
    let dt = play.fixed_dt.unwrap_or(play.frame_dt);
    let shelf = &mut play.shelf;
    shelf.finish(false);
    if going {
        shelf.since += dt;
    }
    // On pausing, as that is when people get up and go.
    if paused && !shelf.paused {
        shelf.since = EVERY;
    }
    // They have had the card up, and read it.
    if shelf.paused && !paused {
        shelf.news = None;
    }
    shelf.paused = paused;
    if shelf.since >= EVERY {
        play.put_away();
    }
}

fn leave(mut leaving: MessageReader<AppExit>, mut play: ResMut<Play>) {
    if leaving.read().next().is_some() && play.shelf.path.is_some() && !play.still {
        let _ = play.put_away_now();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Folder {
            let at = std::env::temp_dir().join(format!("tango-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&at);
            Folder(at)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn an_island_is_put_away_on_pausing_and_opens_as_it_was_left() {
        let folder = Folder::new("pausing");
        let mut play = Play::fresh(42);
        play.shelf = Shelf::at(Some(folder.0.join("island.tango")));
        play.cam = CamMode::Mount;
        play.chart.folded = true;
        let world = play.game.world.clone();
        play.chart.plan(&world, vec![Vec2::new(2600.0, 2400.0), Vec2::new(2700.0, 2300.0)]);
        play.game.clock += 5000.0;
        let clock = play.game.clock;
        let mut app = App::new();
        app.insert_resource(play).add_systems(Update, mind);
        app.update();
        assert!(!app.world().resource::<Play>().shelf.busy(), "not every frame");
        app.world_mut().resource_mut::<Play>().paused = true;
        app.update();
        let mut play = app.world_mut().resource_mut::<Play>();
        play.shelf.finish(true);
        assert!(play.shelf.kept.is_some() && play.shelf.trouble.is_none());
        play.game.clock += 9999.0;
        play.cam = CamMode::Cinema;
        play.chart.folded = false;
        play.chart.plan(&world, Vec::new());
        play.take_out().unwrap();
        assert_eq!(play.game.clock, clock);
        assert!(play.cam == CamMode::Mount && play.chart.folded && play.chart.stops.len() == 2);
    }

    #[test]
    fn a_spoilt_file_is_kept_and_the_one_before_is_opened() {
        let folder = Folder::new("spoilt");
        let path = folder.0.join("island.tango");
        let mut play = Play::fresh(42);
        play.shelf = Shelf::at(Some(path.clone()));
        assert!(play.take_out().is_err(), "there is nothing there");
        let clock = play.game.clock;
        play.put_away_now().unwrap();
        play.game.clock += 600.0;
        play.put_away_now().unwrap();
        std::fs::write(&path, b"Isle of Tango 2 island\n{\"version\":99}\n").unwrap();
        play.take_out().unwrap();
        assert_eq!(play.game.clock, clock);
        assert!(play.shelf.news.is_some(), "the player is told");
        assert!(std::fs::read(beside(&path, "aside-1")).unwrap().ends_with(b"99}\n"));
    }

    #[test]
    fn closing_the_window_saves() {
        let folder = Folder::new("leaving");
        let path = folder.0.join("island.tango");
        let mut play = Play::fresh(42);
        play.shelf = Shelf::at(Some(path.clone()));
        let mut app = App::new();
        app.insert_resource(play).add_message::<AppExit>().add_systems(Last, leave);
        app.update();
        assert!(!path.exists());
        app.world_mut().write_message(AppExit::Success);
        app.update();
        assert!(path.exists());
    }

    #[test]
    fn a_new_island_is_new_and_the_old_one_is_still_there() {
        let folder = Folder::new("again");
        let path = folder.0.join("island.tango");
        let mut play = Play::fresh(42);
        play.shelf = Shelf::at(Some(path.clone()));
        play.put_away_now().unwrap();
        play.put_away_now().unwrap();
        let old = begin_again(&path).unwrap();
        assert_eq!(old.len(), 2);
        assert!(open(&path, &play.game.world.clone()).unwrap().is_none());
        assert!(open(&old[1], &play.game.world.clone()).unwrap().is_some());
    }

    #[test]
    fn it_says_so_when_it_cannot_be_saved() {
        let folder = Folder::new("full");
        std::fs::write(&folder.0, b"a file, where a folder should be").unwrap();
        let mut play = Play::fresh(42);
        play.shelf = Shelf::at(Some(folder.0.join("island.tango")));
        assert!(play.put_away_now().is_err());
        assert!(play.shelf.trouble.is_some() && play.shelf.kept.is_none());
        let _ = std::fs::remove_file(&folder.0);
    }
}
