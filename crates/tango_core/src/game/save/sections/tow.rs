// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Remap;
use crate::world::World;

pub use crate::tow::Tow as State;
/// The tag of what is on the tail hook. A save from before there was a
/// hook has nothing on it.
pub(super) type Saved = Option<String>;

pub(in crate::game) fn new(_: &World, _: f64) -> State {
    State::default()
}

pub(super) fn save(tow: &State) -> Saved {
    tow.tag.clone()
}

pub(super) fn load(_: &World, _: f64, saved: Saved, _: &Remap) -> State {
    State::to(saved)
}
