// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Some parts of the game are registered by being a file in a folder, so
//! that adding one never touches a list somebody else is also adding to.
//! This writes those lists: one line per `.rs` file, in name order, handed
//! to a macro beside the folder that says what being listed means.

use std::path::Path;
use std::{env, fs};

fn main() {
    // `game/save.rs`: each file is one independent section of the save.
    list("src/game/save/sections", "sections", |name, _, file| format!("{name} {file:?}"));
    // `game/events.rs`: each file is one feature's events, `wall.rs` holding `WallEvent`.
    list("src/game/events", "events", |name, title, file| format!("{name} {title} {title}Event {file:?}"));
}

fn list(folder: &str, list: &str, line: impl Fn(&str, &str, &str) -> String) {
    println!("cargo::rerun-if-changed={folder}");
    let folder = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join(folder);
    let mut files: Vec<_> = fs::read_dir(&folder).unwrap().map(|f| f.unwrap().path()).filter(|f| f.extension().is_some_and(|e| e == "rs")).collect();
    files.sort();
    let mut text = format!("{list}! {{\n");
    for file in files {
        let name = file.file_stem().unwrap().to_str().unwrap();
        text += &format!("    {},\n", line(name, &title(name), file.to_str().unwrap()));
    }
    text += "}\n";
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join(format!("{list}.rs")), text).unwrap();
}

/// `night_watch` is `NightWatch`.
fn title(name: &str) -> String {
    name.split('_').map(|word| word[..1].to_uppercase() + &word[1..]).collect()
}
