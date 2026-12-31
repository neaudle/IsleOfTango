// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The folder islands are kept in when the player has not named a file: one
//! save each, called after something found on the shore.
use crate::binds::Binds;
use crate::slots::{Island, Slot};
use crate::{arg_after, save};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

const NAMES: [&str; 16] = [
    "Eider", "Crowberry", "Limpet", "Kittiwake", "Fireweed", "Driftwood", "Puffin", "Sandpiper",
    "Lupine", "Fulmar", "Sea Glass", "Cormorant", "Wild Rye", "Tern", "Moonsnail", "Heather",
];
/// Flags that start a passing visit, which is not kept unless it says so.
const PASSING: [&str; 4] = ["--save", "--from", "--at", "--minute"];

#[derive(Clone, Debug)]
pub struct Shelf(PathBuf);

/// An island on the shelf, by what its first lines say.
#[derive(Clone, Debug)]
pub struct Kept {
    pub name: String,
    /// Island time when it was put down. None if this build cannot open it.
    pub clock: Option<f64>,
    when: SystemTime,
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
        self.0.join(".tango-center-ring").is_file()
    }

    pub fn set_centre_ring(&self, on: bool) -> std::io::Result<()> {
        if self.centre_ring() == on {
            return Ok(());
        }
        let path = self.0.join(".tango-center-ring");
        if on {
            std::fs::File::create_new(path).map(drop)
        } else {
            std::fs::remove_file(path)
        }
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
    pub fn kept(&self) -> Vec<Kept> {
        let Ok(files) = std::fs::read_dir(&self.0) else { return Vec::new() };
        let mut all: Vec<Kept> = files.flatten().filter_map(|f| kept(&f.path())).collect();
        all.sort_by(|a, b| b.when.cmp(&a.when).then_with(|| a.name.cmp(&b.name)));
        all
    }

    pub fn delete(&self, name: &str) -> Result<(), String> {
        // Held while it goes, so nobody is in the middle of playing it.
        let _slot = self.claim(name)?;
        remove(&self.path(name)).map_err(|e| e.to_string())
    }

    /// A new island under a name nobody is using.
    fn fresh(&self) -> Result<Slot, String> {
        let mut why = String::new();
        for round in 1..100 {
            for name in NAMES {
                let name = if round == 1 { name.to_owned() } else { format!("{name} {round}") };
                if self.path(&name).exists() || save::previous(&self.path(&name)).exists() {
                    continue;
                }
                match self.claim(&name) {
                    Ok(slot) => return Ok(slot),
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
            let good = self.kept().into_iter().filter(|k| k.clock.is_some() && Some(k.name.as_str()) != wanted).map(|k| k.name);
            for name in wanted.map(str::to_owned).into_iter().chain(good) {
                let read = self.claim(&name).and_then(|slot| {
                    let path = self.path(&name);
                    let island = match save::open(&path) {
                        Ok(value) => value.ok_or("it is gone")?,
                        Err(why) => {
                            let Some(copy) = fallback(&path).and_then(|p| save::open(&p).ok().flatten()) else {
                                return Err(why);
                            };
                            eprintln!("{name}: {why}. Opened previous save.");
                            trouble = Some(format!("{name} restored from previous save"));
                            copy
                        }
                    };
                    Ok((island, slot))
                });
                match read {
                    Ok((island, slot)) => return Ok(Opened { slot, island: Some(island), trouble }),
                    Err(why) => {
                        eprintln!("Cannot open island {name}: {why}");
                        trouble.get_or_insert(format!("{name} would not open"));
                    }
                }
            }
        }
        Ok(Opened { slot: self.fresh()?, island: None, trouble })
    }
}

/// Called under the island lock, including when discarding the current one.
pub fn remove(path: &Path) -> std::io::Result<()> {
    if let Err(e) = std::fs::remove_file(save::previous(path))
        && e.kind() != std::io::ErrorKind::NotFound
    {
        return Err(e);
    }
    std::fs::remove_file(path)
}

fn fallback(path: &Path) -> Option<PathBuf> {
    let copy = save::previous(path);
    (copy.is_file() && !copy.is_symlink() && save::damaged(&std::fs::read(path).ok()?)).then_some(copy)
}

fn clock(file: std::fs::File) -> Option<f64> {
    let mut lines = BufReader::new(file).lines().map_while(Result::ok);
    save::peek(&lines.next()?, &lines.next()?)
}

fn kept(path: &Path) -> Option<Kept> {
    if path.extension()? != "save" {
        return None;
    }
    let name = path.file_stem()?.to_str()?.to_owned();
    let file = std::fs::File::open(path).ok()?;
    let when = file.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
    let clock = clock(file).or_else(|| clock(std::fs::File::open(fallback(path)?).ok()?));
    Some(Kept { name, clock, when })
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
        let mut play = Play::fresh(42);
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

        // One from another build is newer. It is listed, passed over and left alone.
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
