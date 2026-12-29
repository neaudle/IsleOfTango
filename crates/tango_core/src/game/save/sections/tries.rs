// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Remap;
use crate::world::World;
use std::collections::BTreeMap;

pub use crate::tries::Tries as State;

/// By tag: when it was first done and how many goes it has had.
pub(super) type Saved = BTreeMap<String, (Option<f64>, u32)>;

pub(in crate::game) fn new(world: &World, _: f64) -> State {
    State::new(world)
}

pub(super) fn save(tries: &State) -> Saved {
    tries.tags.iter().zip(&tries.book).filter(|(_, b)| b.1 > 0).map(|(tag, b)| (tag.to_string(), *b)).collect()
}

pub(super) fn load(world: &World, _: f64, saved: Saved, _: &Remap) -> State {
    let mut tries = State::new(world);
    for (tag, book) in tries.tags.iter().zip(&mut tries.book) {
        if let Some(was) = saved.get(*tag) {
            *book = *was;
        }
    }
    tries
}
