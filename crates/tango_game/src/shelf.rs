// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The folder islands are kept in when the player has not named a file: one
//! save each, called after something found on the shore.
use crate::binds::Binds;
use crate::resolution::Scale;
use crate::slots::{Island, Slot};
use crate::{arg_after, save};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

const NAMES: [&str; 16] = [
    "Eider", "Crowberry", "Limpet", "Kittiwake", "Fireweed", "Driftwood", "Puffin", "Sandpiper",
    "Lupine", "Fulmar", "Sea Glass", "Cormorant", "Wild Rye", "Tern", "Moonsnail", "Heather",
];
/// What the menu says of an island from before the game changed. There is room on it for 27 letters.
const OLDER: &str = "The game has been updated";
/// Flags that start a passing visit, which is not kept unless it says so.
const PASSING: [&str; 4] = ["--save", "--from", "--at", "--minute"];

/// Empty files that stand for a preference.
const RING: &str = ".tango-center-ring";
const NO_HINTS: &str = ".tango-no-hints";

#[derive(Clone, Debug)]
pub struct Shelf(PathBuf);

/// An island on the shelf and the time it can resume.
#[derive(Clone, Debug)]
pub struct Kept {
    pub name: String,
    /// Island time when it was put down. None if this build cannot open it.
    pub clock: Option<f64>,
}

/// What to do once this island has been put away.
#[derive(Clone, PartialEq, Debug)]
pub enum Next {
    Quit,
    New,
    Open(String),
    /// Throw away the one that is open, then start again from the title.
    Discard,
}

pub struct Opened {
    pub slot: Slot,
    pub island: Option<Island>,
    /// Why the one asked for is not the one that opened.
    pub trouble: Option<String>,
}

impl Shelf {
    pub fn from_args(args: &[String], playing: bool) -> Result<Option<Self>, String> {
        if let Some(rest) = arg_after(args, "--islands") {
            if args.iter().any(|a| a == "--save" || a == "--from") {
                return Err("--islands cannot be used with --save or --from".into());
            }
            let folder = rest.first().filter(|p| !p.starts_with("--")).ok_or("--islands needs a folder")?;
            return Self::at(PathBuf::from(folder)).map(Some);
        }
        let seeded = args.first().is_some_and(|a| a.parse::<u32>().is_ok());
        if !playing || seeded || args.iter().any(|a| PASSING.contains(&a.as_str())) {
            return Ok(None);
        }
        let home = home().ok_or("nowhere to keep islands. Use --islands FOLDER")?;
        Self::at(home).map(Some)
    }

    pub fn at(folder: PathBuf) -> Result<Self, String> {
        std::fs::create_dir_all(&folder).map_err(|e| format!("Cannot keep islands in {}: {e}", folder.display()))?;
        Ok(Self(folder))
    }

    // A player preference shared by all the islands in this folder.
    pub fn centre_ring(&self) -> bool {
        self.marked(RING)
    }

    pub fn set_centre_ring(&self, on: bool) -> std::io::Result<()> {
        self.mark(RING, on)
    }

    /// Hints come on by themselves, so it is only written down when they are not wanted.
    pub fn no_hints(&self) -> bool {
        self.marked(NO_HINTS)
    }

    pub fn set_no_hints(&self, off: bool) -> std::io::Result<()> {
        self.mark(NO_HINTS, off)
    }

    fn marked(&self, name: &str) -> bool {
        self.0.join(name).is_file()
    }

    fn mark(&self, name: &str, on: bool) -> std::io::Result<()> {
        if self.marked(name) == on {
            return Ok(());
        }
        let path = self.0.join(name);
        if on {
            std::fs::File::create_new(path).map(drop)
        } else {
            std::fs::remove_file(path)
        }
    }

    pub fn far_shadows(&self) -> bool {
        self.marked(".tango-far-shadows")
    }

    pub fn set_far_shadows(&self, far: bool) -> std::io::Result<()> {
        self.mark(".tango-far-shadows", far)
    }

    pub fn scale(&self) -> Scale {
        let saved = std::fs::read_to_string(self.0.join(".tango-scale")).unwrap_or_default();
        [Scale::Native, Scale::ThreeQuarters, Scale::Half].into_iter()
            .find(|scale| scale.label() == saved.trim()).unwrap_or_default()
    }

    pub fn set_scale(&self, scale: Scale) -> std::io::Result<()> {
        std::fs::write(self.0.join(".tango-scale"), scale.label())
    }

    /// What the keys and buttons do, on every island here.
    pub fn controls(&self) -> Binds {
        std::fs::read_to_string(self.0.join(".tango-controls")).map(|text| Binds::read(&text)).unwrap_or_default()
    }

    pub fn set_controls(&self, binds: &Binds) -> std::io::Result<()> {
        std::fs::write(self.0.join(".tango-controls"), binds.written())
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(format!("{name}.save"))
    }

    fn claim(&self, name: &str) -> Result<Slot, String> {
        Slot::claim(self.path(name).to_str().ok_or("the island folder's name cannot be read")?)
    }

    /// Whether another copy of the game has it open.
    pub fn in_use(&self, name: &str) -> bool {
        self.claim(name).is_err()
    }

    /// Everything on the shelf, the last played first.
    fn inventory(&self) -> Vec<(String, SystemTime)> {
        let Ok(files) = std::fs::read_dir(&self.0) else { return Vec::new() };
        // Both checkpoints belong to the same island and share its lock.
        let paths: std::collections::BTreeSet<_> = files.flatten().filter_map(|entry| {
            let mut path = entry.path();
            if path.extension()? == "previous" {
                path.set_extension("");
            }
            (path.extension()? == "save").then_some(path)
        }).collect();
        let mut all: Vec<_> = paths.iter().filter_map(|path| {
            let name = path.file_stem()?.to_str()?.to_owned();
            let file = path.metadata().or_else(|_| save::previous(path).metadata()).ok()?;
            Some((name, file.modified().unwrap_or(SystemTime::UNIX_EPOCH)))
        }).collect();
        all.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        all
    }

    pub fn has_islands(&self) -> bool {
        !self.inventory().is_empty()
    }

    pub fn kept(&self) -> Vec<Kept> {
        self.inventory().into_iter().map(|(name, _)| {
            let clock = save::clock(&self.path(&name));
            Kept { name, clock }
        }).collect()
    }

    pub fn delete(&self, name: &str) -> Result<(), String> {
        // Held while it goes, so nobody is in the middle of playing it.
        let _slot = self.claim(name)?;
        remove(&self.path(name)).map_err(|e| e.to_string())
    }

    /// A new island under a name nobody is using.
    fn fresh(&self) -> Result<Slot, String> {
        let mut why = String::from("No island names available");
        for round in 1..100 {
            for name in NAMES {
                let name = if round == 1 { name.to_owned() } else { format!("{name} {round}") };
                let path = self.path(&name);
                let vacant = || missing(&path) && missing(&save::previous(&path));
                if !vacant() {
                    continue;
                }
                match self.claim(&name) {
                    // Another writer may have finished between the check and the lock.
                    Ok(slot) if vacant() => return Ok(slot),
                    Ok(_) => continue,
                    Err(e) => why = e,
                }
            }
        }
        Err(why)
    }

    /// The island asked for, or the last one played that opens, or a new one.
    /// One that will not open is left as it is.
    pub fn open(&self, wanted: Option<&str>, new: bool) -> Result<Opened, String> {
        let mut trouble = None;
        if !new {
            let others = self.inventory().into_iter().map(|(name, _)| name)
                .filter(|name| Some(name.as_str()) != wanted);
            for name in wanted.map(str::to_owned).into_iter().chain(others) {
                let read = self.claim(&name).and_then(|slot| {
                    let path = self.path(&name);
                    let (loaded, previous) = save::resume(&path)?;
                    let migrated = loaded.preserve(&slot)?.is_some();
                    if previous {
                        trouble = Some("Previous save restored".into());
                    } else if migrated {
                        trouble.get_or_insert_with(|| OLDER.into());
                    }
                    Ok((loaded.island, slot))
                });
                match read {
                    Ok((island, slot)) => return Ok(Opened { slot, island: Some(island), trouble }),
                    Err(why) => {
                        eprintln!("Cannot open island {name}: {why}");
                        if wanted == Some(name.as_str()) || save::clock(&self.path(&name)).is_some() {
                            trouble.get_or_insert(format!("{name} would not open"));
                        }
                    }
                }
            }
        }
        Ok(Opened { slot: self.fresh()?, island: None, trouble })
    }
}

/// Called under the island lock, including when discarding the current one.
pub fn remove(path: &Path) -> std::io::Result<()> {
    // Remove the backup first so an interrupted deletion cannot bring it back.
    for file in [&save::before(path), &save::previous(path), path] {
        if let Err(e) = std::fs::remove_file(file)
            && e.kind() != ErrorKind::NotFound
        {
            return Err(e);
        }
    }
    Ok(())
}

// A dangling link or an unreadable file still occupies the name.
fn missing(path: &Path) -> bool {
    path.symlink_metadata().is_err_and(|e| e.kind() == ErrorKind::NotFound)
}

/// Where this system keeps what programs save.
fn home() -> Option<PathBuf> {
    let set = |name| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    if cfg!(target_os = "windows") {
        set("APPDATA").map(|p| p.join("Isle of Tango").join("islands"))
    } else if cfg!(target_os = "macos") {
        set("HOME").map(|p| p.join("Library/Application Support/Isle of Tango/islands"))
    } else {
        set("XDG_DATA_HOME").or_else(|| set("HOME").map(|p| p.join(".local/share"))).map(|p| p.join("isle-of-tango/islands"))
    }
}

/// The arguments for the next run: the same, but for which island.
fn again(args: &[String], next: &Next) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = args.iter();
    while let Some(a) = rest.next() {
        match a.as_str() {
            "--new" => {}
            "--open" => drop(rest.next()),
            _ => out.push(a.clone()),
        }
    }
    match next {
        Next::New => out.push("--new".into()),
        Next::Open(name) => out.extend(["--open".into(), name.clone()]),
        Next::Quit | Next::Discard => {}
    }
    out
}

/// Everything drawn is built once from its island, so another island is
/// another run of the game. Let go of the old one before calling this.
pub fn go(args: &[String], next: &Next) -> std::io::Result<()> {
    let mut command = Command::new(std::env::current_exe()?);
    command.args(again(args, next));
    #[cfg(target_os = "linux")]
    return Err(std::os::unix::process::CommandExt::exec(&mut command));
    #[cfg(not(target_os = "linux"))]
    command.spawn().map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Play;

    fn store(slot: &Slot, clock: f64) {
        let mut play = Play::fresh();
        play.game.clock = clock;
        let rig = crate::camera::Rig::behind(&play.game.rover);
        save::now(&play, &rig, &slot.path).unwrap();
    }

    #[test]
    fn islands_are_kept_found_and_thrown_away() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/shelf-{}", std::process::id()));
        let shelf = Shelf::at(folder.clone()).unwrap();
        let first = shelf.open(None, false).unwrap();
        assert!(first.island.is_none() && shelf.kept().is_empty(), "nothing is kept until it is played");
        store(&first.slot, 540_000.0);
        let second = shelf.open(None, true).unwrap();
        assert_ne!(first.slot.path, second.slot.path);
        assert!(shelf.in_use(NAMES[0]) && shelf.delete(NAMES[0]).is_err(), "somebody is on it");
        drop((first, second));

        // Something else is newer. It is listed, passed over and left alone.
        let old = folder.join("Old.save");
        std::fs::write(&old, "drive\nTango island 1\n").unwrap();
        let clock = |name| shelf.kept().into_iter().find(|k| k.name == name).unwrap().clock;
        assert_eq!((clock("Old"), clock(NAMES[0])), (None, Some(540_000.0)));
        let opened = shelf.open(None, false).unwrap();
        assert_eq!(opened.island.unwrap().0.clock, 540_000.0);
        assert!(opened.trouble.is_none());
        drop(opened.slot);
        let opened = shelf.open(Some("Old"), false).unwrap();
        assert!(opened.island.is_some() && opened.trouble.is_some(), "it says so and opens the last good one");
        drop(opened.slot);
        assert!(old.exists());

        shelf.delete(NAMES[0]).unwrap();
        assert!(shelf.open(None, false).unwrap().island.is_none());
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// Watched, and put down by a game with another idea of what a view and an island are.
    #[test]
    fn an_island_from_an_older_game_goes_on() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/older-{}", std::process::id()));
        let shelf = Shelf::at(folder.clone()).unwrap();
        let slot = shelf.fresh().unwrap();
        let path = PathBuf::from(&slot.path);
        store(&slot, 777_600.0);
        drop(slot);
        let saved = std::fs::read_to_string(&path).unwrap();
        let body = saved.splitn(4, '\n').nth(3).unwrap().replace("doing:Indoors", "doing:Dancing");
        let sum = |text: &str| crc32fast::hash(text.as_bytes());
        let view = "(mode:Cinema,crane:3,clock:777600.0)";
        let old = format!("View 1 {:08x} {view}\nTango island 9\n{:08x}\n{body}", sum(view), sum(&body));
        std::fs::write(&path, &old).unwrap();
        assert_eq!(shelf.kept()[0].clock, Some(777_600.0));

        // Visiting needs no backup. Taking over requires room to keep one.
        let start = |flag: &str| crate::slots::start(&[flag.into(), path.to_str().unwrap().into()], false);
        assert!(start("--from").unwrap().1.is_some());
        assert!(!save::before(&path).exists());
        std::fs::create_dir(save::before(&path)).unwrap();
        assert!(start("--save").is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), old);
        std::fs::remove_dir(save::before(&path)).unwrap();

        // Replacing the backup must leave other copies of its old contents intact.
        let archive = folder.join("archive");
        std::fs::write(&archive, b"earlier checkpoint").unwrap();
        std::fs::hard_link(&archive, save::before(&path)).unwrap();
        let opened = shelf.open(None, false).unwrap();
        assert_eq!(opened.trouble.as_deref(), Some(OLDER));
        assert_eq!(std::fs::read(archive).unwrap(), b"earlier checkpoint");
        let (game, session) = opened.island.unwrap();
        assert_eq!((game.clock, session.mode), (777_600.0, crate::CamMode::Cinema));
        let (play, rig) = session.load(game, true);
        assert!(play.cinema.is_some());
        save::now(&play, &rig, &opened.slot.path).unwrap();
        drop(opened.slot);
        assert_eq!(std::fs::read_to_string(save::before(&path)).unwrap(), old, "what it was is still there");
        let again = shelf.open(None, false).unwrap();
        assert!(again.trouble.is_none() && again.island.is_some());
        drop(again.slot);

        // If only the previous checkpoint opens, preserve that file under the main name.
        std::fs::remove_file(save::before(&path)).unwrap();
        std::fs::write(&path, b"View 1 ").unwrap();
        std::fs::write(save::previous(&path), &old).unwrap();
        let recovered = shelf.open(None, false).unwrap();
        assert!(recovered.island.is_some());
        assert_eq!(std::fs::read_to_string(save::before(&path)).unwrap(), old);
        drop(recovered.slot);

        shelf.delete(NAMES[0]).unwrap();
        assert!(!save::before(&path).exists());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn resume_when_only_the_previous_checkpoint_survives() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/previous-{}", std::process::id()));
        let shelf = Shelf::at(folder.clone()).unwrap();
        let primary = shelf.path(NAMES[0]);
        let previous = save::previous(&primary);
        let slot = shelf.fresh().unwrap();
        store(&slot, 540_000.0);
        drop(slot);
        std::fs::rename(&primary, &previous).unwrap();

        assert_ne!(Path::new(&shelf.fresh().unwrap().path), primary);
        let opened = shelf.open(None, false).unwrap();
        let (game, session) = opened.island.unwrap();
        assert_eq!(game.clock, 540_000.0);
        assert!(opened.trouble.is_some());
        assert_eq!(Path::new(&opened.slot.path), primary);
        assert!(!primary.exists(), "browsing should leave the files alone");
        let (mut play, rig) = session.load(game, true);
        play.game.clock += 30.0;
        save::now(&play, &rig, &opened.slot.path).unwrap();
        drop(opened.slot);
        assert!(previous.exists());
        let kept = shelf.kept();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].clock, Some(540_030.0));
        std::fs::remove_file(primary).unwrap();
        shelf.delete(NAMES[0]).unwrap();
        assert!(!previous.exists());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_next_run_only_changes_island() {
        let args = ["--open", "Eider", "--window-size", "800", "600", "--new"].map(String::from);
        assert_eq!(again(&args, &Next::Open("Sea Glass".into())), ["--window-size", "800", "600", "--open", "Sea Glass"]);
        assert_eq!(again(&args, &Next::Discard), ["--window-size", "800", "600"]);
        for passing in [&["42"][..], &["--save", "x"], &["--at", "1", "2"]] {
            let args: Vec<String> = passing.iter().map(|a| a.to_string()).collect();
            assert!(Shelf::from_args(&args, true).unwrap().is_none());
        }
    }
}
