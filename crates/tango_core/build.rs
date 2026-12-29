// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Some parts of the game are registered by being a file in a folder, so
//! that adding one never touches a list somebody else is also adding to.
//! This writes those lists: one entry per file, in name order, handed
//! to a macro beside the folder that says what being listed means.

use std::path::Path;
use std::{env, fs};

fn main() {
    // `game/save.rs`: each file is one independent section of the save.
    list("src/game/save/sections", "rs", "sections", |name, _, file| format!("{name} {file:?}"));
    // `game/events.rs`: each file is one feature's events, `wall.rs` holding `WallEvent`.
    list("src/game/events", "rs", "events", |name, title, file| format!("{name} {title} {title}Event {file:?}"));
    // The variants of the saved enum must expand together. Pass the
    // declarations through verbatim, leaving Rust to parse the fields.
    // `island/residents.rs`: each file is one person, `maro.rs` being `MARO`.
    list("src/island/residents", "rs", "residents", |name, _, file| format!("{name} {} {file:?}", name.to_uppercase()));
    // `island/households.rs`: each file is everybody under one roof.
    list("src/island/households", "rs", "households", |name, _, file| format!("{name} {file:?}"));
    // `island/errands.rs`: each file is one errand, `paint.rs` being `PAINT_ERRAND`.
    list("src/island/errands", "rs", "errands", |name, _, file| format!("{name} {}_ERRAND {file:?}", name.to_uppercase()));
    // `island/runs.rs`: each file is one load that goes round, `fish.rs` being `FISH_RUN`.
    list("src/island/runs", "rs", "runs", |name, _, file| format!("{name} {}_RUN {file:?}", name.to_uppercase()));
    // `island/sights.rs`: each file is somewhere one person would take a rover to see.
    list("src/island/sights", "rs", "sights", |name, _, file| format!("{name} {file:?}"));
    // `cargo.rs`: each file is one kind of loose thing, `tote.rs` being `ItemKind::Tote`.
    list("src/cargo/kinds", "rs", "kinds", |name, title, file| format!("{name} {title} {file:?}"));
    // `island/stock.rs`: each file is some of the loose things the island starts with.
    list("src/island/stock", "rs", "stock", |name, _, file| format!("{name} {file:?}"));
    list("src/ledger", "deeds", "deeds", |_, _, file| fs::read_to_string(file).unwrap().trim_end().to_owned());
}

fn list(folder: &str, extension: &str, list: &str, line: impl Fn(&str, &str, &str) -> String) {
    println!("cargo::rerun-if-changed={folder}");
    let folder = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join(folder);
    let mut files: Vec<_> = fs::read_dir(&folder).unwrap().map(|f| f.unwrap().path()).filter(|f| f.extension().is_some_and(|e| e == extension)).collect();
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
