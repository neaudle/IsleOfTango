// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What is in the tool bin, by the names things are saved under. A save from
//! before there was one finds it as the depot sells it.

use super::Remap;
use crate::world::World;
use serde::{Deserialize, Serialize};

pub use crate::game::bin::Bin as State;

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Saved {
    inside: Vec<String>,
    pick: usize,
}

impl Default for Saved {
    fn default() -> Self {
        Saved { inside: vec!["hammer".into()], pick: 0 }
    }
}

pub(in crate::game) fn new(_: &World, _: f64) -> State {
    let stock = Saved::default();
    State::holding(stock.inside, stock.pick)
}

pub(super) fn save(bin: &State) -> Saved {
    Saved { inside: bin.tags(), pick: bin.pick }
}

pub(super) fn load(_: &World, _: f64, saved: Saved, _: &Remap) -> State {
    State::holding(saved.inside, saved.pick)
}
