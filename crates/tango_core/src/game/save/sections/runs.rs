// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Remap;
use crate::runs::{RunSave, Runs};
use crate::world::World;

pub type State = Runs;
pub(super) type Saved = Vec<RunSave>;

pub(in crate::game) fn new(world: &World, clock: f64) -> State {
    Runs::new(world, clock)
}

pub(super) fn save(runs: &State) -> Saved {
    runs.save()
}

// A save from before there was regular work finds the first loads just packed.
pub(super) fn load(world: &World, clock: f64, saved: Saved, _: &Remap) -> State {
    let mut runs = new(world, clock);
    runs.restore(&saved);
    runs
}
