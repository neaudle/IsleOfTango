// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Remap;
use crate::world::World;
use serde::{Deserialize, Serialize};

pub use crate::wagon::Hitch as State;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Saved {
    on: Option<String>,
    spent: bool,
}

pub(in crate::game) fn new(_: &World, _: f64) -> State {
    State::default()
}

pub(super) fn save(hitch: &State) -> Saved {
    Saved { on: hitch.tag.clone(), spent: hitch.spent }
}

pub(super) fn load(_: &World, _: f64, saved: Saved, _: &Remap) -> State {
    let mut hitch = State::default();
    (hitch.tag, hitch.spent) = (saved.on, saved.spent);
    hitch
}
