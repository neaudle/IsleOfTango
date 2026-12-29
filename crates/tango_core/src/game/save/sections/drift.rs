// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Remap;
use crate::world::World;

pub use crate::drift::Drift as State;
pub(super) type Saved = crate::drift::Saved;

pub(in crate::game) fn new(world: &World, clock: f64) -> State {
    State::new(world, clock)
}

pub(super) fn save(drift: &State) -> Saved {
    drift.save()
}

pub(super) fn load(world: &World, clock: f64, saved: Saved, _: &Remap) -> State {
    let mut drift = State::new(world, clock);
    drift.restore(&saved);
    drift
}
