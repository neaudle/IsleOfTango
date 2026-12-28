// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Remap;
use crate::world::World;

pub use crate::winch::Winch as State;

pub(super) type Saved = Option<State>;

pub(in crate::game) fn new(_: &World, _: f64) -> State {
    State::default()
}

pub(super) fn save(winch: &State) -> Saved {
    (!winch.stowed()).then_some(*winch)
}

pub(super) fn load(_: &World, _: f64, saved: Saved, _: &Remap) -> State {
    saved.unwrap_or_default()
}
