// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Remap;
use crate::people::pantry::Pantry;
use crate::world::World;

pub use crate::people::pantry::Pantry as State;
pub(super) type Saved = Pantry;

pub(in crate::game) fn new(_: &World, _: f64) -> State {
    State::default()
}

pub(super) fn save(pantry: &State) -> Saved {
    pantry.clone()
}

pub(super) fn load(_: &World, _: f64, saved: Saved, now: &Remap) -> State {
    saved.moved(now)
}
