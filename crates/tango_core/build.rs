// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#[path = "../registration.rs"]
mod registration;
use registration::list;

fn main() {
    // `island/residents.rs`: each file is one person, `maro.rs` being `MARO`.
    list("src/island/residents", "residents", |name, _, file| format!("{name} {} {file:?}", name.to_uppercase()));
    // `island/households.rs`: each file is everybody under one roof.
    list("src/island/households", "households", |name, _, file| format!("{name} {file:?}"));
    // `cargo.rs`: each file is one kind of loose thing, `plank.rs` being `ItemKind::Plank`.
    list("src/cargo/kinds", "kinds", |name, title, file| format!("{name} {title} {file:?}"));
    // `island/stock.rs`: each file is some of the loose things the island starts with.
    list("src/island/stock", "stock", |name, _, file| format!("{name} {file:?}"));
}
