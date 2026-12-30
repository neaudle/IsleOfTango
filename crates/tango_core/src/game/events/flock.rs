// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::Game;
use crate::ledger::Deed;
use glam::{Vec2, Vec3Swizzles};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FlockEvent {
    /// The dark ewe took to trailing after the rover, the first time.
    Followed,
    /// A sheep that had strayed is back with the others, with the rover's help.
    Herded(usize),
    /// They have come to something to eat that the rover brought, the first time.
    Fed,
}

impl FlockEvent {
    pub(in crate::game) fn history(self, game: &Game) -> Option<(Deed, Vec2)> {
        let here = game.rover.pos.xz();
        Some(match self {
            Self::Followed => (Deed::Followed, here),
            Self::Herded(i) => (Deed::Herded(i), here),
            Self::Fed => (Deed::Fed, here),
        })
    }
}
