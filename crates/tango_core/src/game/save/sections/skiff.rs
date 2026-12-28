// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Remap;
use crate::skiff::Skiff;
use crate::world::World;

pub type State = Skiff;
pub(super) type Saved = Option<crate::skiff::Saved>;

pub(in crate::game) fn new(world: &World, _: f64) -> State {
    Skiff::new(world)
}

pub(super) fn save(skiff: &State) -> Saved {
    Some(skiff.save())
}

// A save from before the skiff could float has it on its trestles. If
// everything it was waiting on is already done, it goes in the next day.
pub(super) fn load(world: &World, clock: f64, saved: Saved, _: &Remap) -> State {
    let mut skiff = new(world, clock);
    if let Some(saved) = saved {
        skiff.restore(saved);
    }
    skiff
}
