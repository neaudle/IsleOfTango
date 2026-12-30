// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Remap;
use crate::game::washer::TANK;
use crate::world::World;

pub use crate::game::washer::Washer as State;

/// What is in the tank, litres. A washer nobody has used yet is full, and the
/// wand goes back in its clip when a game is put away.
pub(super) type Saved = Option<f32>;

pub(in crate::game) fn new(_: &World, _: f64) -> State {
    State { water: TANK, ..Default::default() }
}

pub(super) fn save(washer: &State) -> Saved {
    Some(washer.water)
}

pub(super) fn load(_: &World, _: f64, saved: Saved, _: &Remap) -> State {
    State { water: saved.filter(|w| w.is_finite()).map_or(TANK, |w| w.clamp(0.0, TANK)), ..Default::default() }
}
