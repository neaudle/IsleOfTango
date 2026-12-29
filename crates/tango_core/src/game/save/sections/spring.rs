// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Remap;
use crate::world::World;

pub use crate::spring::Spring as State;
pub(super) type Saved = Option<State>;

pub(in crate::game) fn new(world: &World, clock: f64) -> State {
    State::new(world, clock)
}

pub(super) fn save(spring: &State) -> Saved {
    Some(*spring)
}

/// A save from before there was a spring finds it as a new game would.
pub(super) fn load(world: &World, clock: f64, saved: Saved, _: &Remap) -> State {
    saved.map_or_else(|| State::new(world, clock), |s| State::restored(world, clock, s))
}
