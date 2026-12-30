// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the driver has told the parts that otherwise see to themselves.
//! `None` leaves one to it.

use super::Remap;
use crate::world::World;

#[derive(Clone, Copy, PartialEq, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct State {
    /// The drive's blower.
    pub fan: Option<bool>,
    /// The differential locks.
    pub locks: Option<bool>,
    /// The lamps wait to be thrown, however dark it gets.
    pub no_dusk: bool,
}

pub(super) type Saved = State;

pub(in crate::game) fn new(_: &World, _: f64) -> State {
    State::default()
}

pub(super) fn save(panel: &State) -> Saved {
    *panel
}

pub(super) fn load(_: &World, _: f64, saved: Saved, _: &Remap) -> State {
    saved
}
