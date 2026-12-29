// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Remap;
use crate::world::World;

pub use crate::drone::Drone as State;

/// How full it is. One saved in the air is back on its perch.
pub(super) type Saved = Option<f32>;

pub(in crate::game) fn new(_: &World, _: f64) -> State {
    State::default()
}

pub(super) fn save(drone: &State) -> Saved {
    Some(drone.charge)
}

pub(super) fn load(_: &World, _: f64, saved: Saved, _: &Remap) -> State {
    State::charged(saved.unwrap_or(1.0).clamp(0.0, 1.0))
}
