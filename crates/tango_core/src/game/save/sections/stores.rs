// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Remap;
use crate::world::World;

pub use crate::game::stores::Stores as State;
/// A save from before there was a book has nothing in it. What its errands
/// were worth is paid in as soon as it is played.
pub(super) type Saved = State;

pub(in crate::game) fn new(_: &World, _: f64) -> State {
    State::default()
}

pub(super) fn save(stores: &State) -> Saved {
    stores.clone()
}

pub(super) fn load(_: &World, _: f64, saved: Saved, _: &Remap) -> State {
    saved
}
