// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Remap;
use crate::world::World;

pub use crate::works::Works as State;
pub(super) type Saved = crate::works::Saved;

pub(in crate::game) fn new(world: &World, clock: f64) -> State {
    State::new(world, clock)
}

pub(super) fn save(works: &State) -> Saved {
    works.save()
}

// A save from before there was any of this begins with the gap.
pub(super) fn load(world: &World, clock: f64, saved: Saved, _: &Remap) -> State {
    let mut works = State::new(world, clock);
    works.restore(world, &saved);
    works
}
