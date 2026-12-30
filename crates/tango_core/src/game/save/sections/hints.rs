// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Remap;
use crate::world::World;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// Keyboard/mouse and controller have different speed controls, in that order.
    pub held_speed: [bool; 2],
    pub adjusted_speed: [bool; 2],
    pub shifted: [bool; 2],
    /// They have had the display's operating menu open.
    pub menu: [bool; 2],
    /// They have had Chompy fetch something, and put it down again.
    pub chomped: [bool; 2],
    pub laid: [bool; 2],
    /// They have squeezed the washer's trigger.
    pub sprayed: [bool; 2],
    /// They have had Chompy hit something with the hammer.
    pub hammered: [bool; 2],
}

pub(super) type Saved = Option<State>;

pub(in crate::game) fn new(_: &World, _: f64) -> State {
    State::default()
}

pub(super) fn save(state: &State) -> Saved {
    Some(*state)
}

pub(super) fn load(_: &World, _: f64, saved: Saved, _: &Remap) -> State {
    saved.unwrap_or_default()
}
