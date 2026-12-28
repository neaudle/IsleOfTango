// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Lists the files in `src/notices/` for `notices.rs`, in name order, so
//! that a feature's lines across the top of the screen are one file of its
//! own and no list has to be edited (see `tango_core/build.rs`).

use std::path::Path;
use std::{env, fs};

fn main() {
    println!("cargo::rerun-if-changed=src/notices");
    let folder = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("src/notices");
    let mut files: Vec<_> = fs::read_dir(&folder).unwrap().map(|f| f.unwrap().path()).filter(|f| f.extension().is_some_and(|e| e == "rs")).collect();
    files.sort();
    let mut text = String::from("notices! {\n");
    for file in files {
        let name = file.file_stem().unwrap().to_str().unwrap();
        // `night_watch` announces `Event::NightWatch`.
        let title: String = name.split('_').map(|word| word[..1].to_uppercase() + &word[1..]).collect();
        text += &format!("    {name} {title} {:?},\n", file.to_str().unwrap());
    }
    text += "}\n";
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("notices.rs"), text).unwrap();
}
