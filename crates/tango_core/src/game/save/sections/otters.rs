// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Remap;
use crate::otters::{self, Otters};
use crate::world::World;

pub type State = Option<Otters>;
pub(super) type Saved = Option<otters::Saved>;

pub(in crate::game) fn new(world: &World, _: f64) -> State {
    Otters::new(world)
}

pub(super) fn save(otters: &State) -> Saved {
    otters.as_ref().map(Otters::save)
}

// They are back in the weed by the time anybody looks: only what they
// have made of the rover is worth keeping.
pub(super) fn load(world: &World, clock: f64, saved: Saved, _: &Remap) -> State {
    let mut otters = new(world, clock);
    if let (Some(otters), Some(saved)) = (&mut otters, saved) {
        otters.restore(saved);
    }
    otters
}
