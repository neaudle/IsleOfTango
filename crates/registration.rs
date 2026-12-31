// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Stable, name-ordered module lists for the game, simulation and tests.
use std::{env, fs, path::Path};

pub fn modules(folder: &str) -> Vec<(String, String)> {
    println!("cargo::rerun-if-changed={folder}");
    let folder = Path::new(&env::var_os("CARGO_MANIFEST_DIR").unwrap()).join(folder);
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let (name, file) = if path.extension().is_some_and(|e| e == "rs") && path.is_file() {
            (path.file_stem().unwrap(), path.clone())
        } else if path.join("mod.rs").is_file() {
            (path.file_name().unwrap(), path.join("mod.rs"))
        } else {
            continue;
        };
        found.push((name.to_str().unwrap().to_owned(), file.into_os_string().into_string().unwrap()));
    }
    found.sort();
    found
}

pub fn write(list: &str, text: String) {
    let path = Path::new(&env::var_os("OUT_DIR").unwrap()).join(format!("{list}.rs"));
    if fs::read_to_string(&path).as_ref().ok() != Some(&text) {
        fs::write(path, text).unwrap();
    }
}

/// The macro beside each folder says what being listed means.
#[allow(dead_code)] // The test harness emits module declarations directly.
pub fn list(folder: &str, list: &str, line: impl Fn(&str, &str, &str) -> String) {
    let mut text = format!("{list}! {{\n");
    for (name, file) in modules(folder) {
        // `night_watch` is `NightWatch`.
        let title: String = name.split('_').map(|word| word[..1].to_uppercase() + &word[1..]).collect();
        text += &format!("    {},\n", line(&name, &title, &file));
    }
    text += "}\n";
    write(list, text);
}
