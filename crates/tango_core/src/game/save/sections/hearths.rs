// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Remap;
use crate::hearth::{HearthSave, Hearths};
use crate::world::World;

pub type State = Hearths;
pub(super) type Saved = HearthSave;

pub(in crate::game) fn new(world: &World, clock: f64) -> State {
    Hearths::new(world, clock)
}

pub(super) fn save(hearths: &State) -> Saved {
    hearths.save()
}

// A save from before piles went down finds them as a new game would.
pub(super) fn load(world: &World, clock: f64, saved: Saved, _: &Remap) -> State {
    let mut hearths = new(world, clock);
    hearths.restore(&saved);
    hearths
}
