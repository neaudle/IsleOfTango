// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the driver has told the parts that otherwise see to themselves.
//! `None` leaves one to it.

use super::Remap;
use crate::game::accessory::Switch;
use crate::world::World;

#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct State {
    /// The drive's blower.
    pub fan: Option<bool>,
    /// The differential locks.
    pub locks: Option<bool>,
    /// The lamps wait to be thrown, however dark it gets.
    pub no_dusk: bool,
    pub lamp_input: Option<Switch>,
    pub tyre_input: Option<Switch>,
    pub blower_input: Option<Switch>,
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

impl Default for State {
    fn default() -> Self {
        Self {
            fan: None, locks: None, no_dusk: false,
            lamp_input: Some(Switch::Lamps),
            tyre_input: Some(Switch::Tyres),
            blower_input: Some(Switch::Blower),
        }
    }
}
