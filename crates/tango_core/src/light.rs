// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The light on Tern Holm and the clock that says when to go over to it.
//! It burns from dusk to daylight and whenever fog shuts the bay in.

use crate::game::{DUSK, Game};
use crate::island;
use crate::world::STRAND_CROWN;

/// Real seconds the lens takes to go round once.
pub const TURN: f64 = 12.0;

impl Game {
    /// Is there a flame in it just now?
    pub fn light_burns(&self) -> bool {
        self.world.place_named(island::HOLM).is_some() && (self.light_at(island::LIGHT) < DUSK || self.sky_at(island::LIGHT).fog > 0.45)
    }

    /// Whether the road over the sands is out of the water.
    pub fn strand_bare(&self) -> bool {
        self.world.tide() < STRAND_CROWN
    }
}
