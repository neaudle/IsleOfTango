// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Remap;
use crate::world::World;

pub use crate::scree::Scree as State;

// Where each stone lies is the stone's own business and is saved with it.
// Nothing else here outlasts a session.
pub(super) type Saved = Option<bool>;

pub(in crate::game) fn new(world: &World, _: f64) -> State {
    State::new(world)
}

pub(super) fn save(_: &State) -> Saved {
    None
}

pub(super) fn load(world: &World, _: f64, _: Saved, _: &Remap) -> State {
    State::new(world)
}
