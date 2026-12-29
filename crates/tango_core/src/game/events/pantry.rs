// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::Game;
use crate::ledger::Deed;
use glam::{Vec2, Vec3Swizzles};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PantryEvent {
    /// The rover's lens found somebody at a pie in the night: who.
    Caught(usize),
    /// Asked about it, the rover said it was not them: who, and whose pie.
    Kept(usize, usize),
    /// Or that it was.
    Told(usize, usize),
    /// They have had it out with the rover, one way or the other: who.
    Settled(usize),
}

impl PantryEvent {
    pub(in crate::game) fn history(self, game: &Game) -> Option<(Deed, Vec2)> {
        let here = game.rover.pos.xz();
        Some(match self {
            Self::Caught(p) => (Deed::Nibbled(p), here),
            Self::Kept(p, q) => (Deed::KeptMum(p, q), here),
            Self::Told(p, q) => (Deed::ToldOn(p, q), here),
            Self::Settled(_) => return None,
        })
    }
}
