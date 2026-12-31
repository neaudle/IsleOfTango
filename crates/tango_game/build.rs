// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#[path = "../registration.rs"]
mod registration;
use registration::list;

fn main() {
    // `main.rs`: each file, or folder with a `mod.rs`, is one part with a `plugin`.
    list("src/parts", "parts", |name, _, file| format!("{name} {file:?}"));
    // `parts/things/mod.rs`: `net_float.rs` draws `ItemKind::NetFloat`.
    list("src/parts/things/kinds", "things", |name, title, file| format!("{name} {title} {file:?}"));
}
