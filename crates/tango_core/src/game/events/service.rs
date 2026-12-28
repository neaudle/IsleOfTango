// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::Game;
use crate::ledger::Deed;
use crate::island;
use crate::setup::Dial;
use glam::{Vec2, Vec3Swizzles};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ServiceEvent {
    ChargerOn,
    ChargerOff,
    /// The jetty charger gained or lost its battery.
    JettyPower(bool),
    /// A spanner moved one of the rover's settings a hole.
    Tuned(Dial),
    /// The rover drove away from a post set up differently from how it came.
    Refitted,
}

impl ServiceEvent {
    pub(in crate::game) fn history(self, game: &Game) -> Option<(Deed, Vec2)> {
        let here = game.rover.pos.xz();
        Some(match self {
            Self::JettyPower(on) => (Deed::Cradle(on), island::JETTY_CRADLE),
            Self::Refitted => (Deed::Tuned(game.setup), here),
            Self::ChargerOn | Self::ChargerOff | Self::Tuned(_) => return None,
        })
    }
}
