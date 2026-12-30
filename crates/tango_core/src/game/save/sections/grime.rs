// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Remap;
use crate::grime::WallSave;
use crate::world::World;

pub use crate::grime::Grime as State;

/// Only the walls that have been washed, each by where it stands.
pub(super) type Saved = Vec<WallSave>;

pub(in crate::game) fn new(_: &World, clock: f64) -> State {
    State::new(clock)
}

pub(super) fn save(grime: &State) -> Saved {
    grime.save()
}

pub(super) fn load(world: &World, clock: f64, saved: Saved, _: &Remap) -> State {
    State::restored(world, clock, saved)
}
