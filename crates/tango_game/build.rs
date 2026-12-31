// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Some parts of the window are registered by being a file in a folder, so
//! that adding one never touches a list somebody else is also adding to
//! (see `tango_core/build.rs`). This writes those lists, in name order.

use std::path::Path;
use std::{env, fs};

fn main() {
    // `main.rs`: each file, or folder with a `mod.rs`, is one part with a `plugin`.
    list("src/parts", "parts", |name, _, file| format!("{name} {file:?}"));
    // `parts/things/mod.rs`: `net_float.rs` draws `ItemKind::NetFloat`.
    list("src/parts/things/kinds", "things", |name, title, file| format!("{name} {title} {file:?}"));
    // `parts/rover_view/stickers.rs`: `rope.png` is from Rope House.
    list("assets/stickers", "stickers", |name, _, file| format!("{name:?} {file:?}"));
}

fn list(folder: &str, list: &str, line: impl Fn(&str, &str, &str) -> String) {
    println!("cargo::rerun-if-changed={folder}");
    let folder = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join(folder);
    let mut found: Vec<(String, String)> = Vec::new();
    for entry in fs::read_dir(&folder).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_stem().unwrap().to_str().unwrap().to_owned();
        if path.extension().is_some_and(|e| e == "rs" || e == "png") {
            found.push((name, path.to_str().unwrap().to_owned()));
        } else if path.join("mod.rs").is_file() {
            found.push((name, path.join("mod.rs").to_str().unwrap().to_owned()));
        }
    }
    found.sort();
    let mut text = format!("{list}! {{\n");
    for (name, file) in found {
        // `night_watch` is `NightWatch`.
        let title: String = name.split('_').map(|word| word[..1].to_uppercase() + &word[1..]).collect();
        text += &format!("    {},\n", line(&name, &title, &file));
    }
    text += "}\n";
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join(format!("{list}.rs")), text).unwrap();
}
