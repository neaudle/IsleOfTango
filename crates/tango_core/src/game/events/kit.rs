// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::Game;
use crate::ledger::Deed;
use glam::{Vec2, Vec3Swizzles};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum KitEvent {
    /// A fitting seated on the rover: which thing.
    Fitted(usize),
    /// A pennant came off the aerial to make way for another: which thing.
    Shed(usize),
    /// The claw lifted a fitting off the rover: which thing.
    Unfitted(usize),
}

impl KitEvent {
    pub(in crate::game) fn history(self, game: &Game) -> Option<(Deed, Vec2)> {
        match self {
            Self::Fitted(i) => Some((Deed::Fitted(i), game.rover.pos.xz())),
            Self::Shed(_) | Self::Unfitted(_) => None,
        }
    }
}
