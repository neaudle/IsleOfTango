// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::Game;
use crate::ledger::Deed;
use glam::{Vec2, Vec3Swizzles};

/// Each names whoever it happened to, and ends with their house.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HearthEvent {
    /// Wood the rover brought went on somebody's pile.
    Warmed(usize, usize),
    /// Somebody burned the last of theirs.
    RanOut(usize, usize),
    /// The first sent some round to the second.
    Lent(usize, usize, usize),
}

impl HearthEvent {
    pub(in crate::game) fn history(self, game: &Game) -> Option<(Deed, Vec2)> {
        let (deed, house) = match self {
            Self::Warmed(who, house) => (Deed::BroughtWood(who), house),
            Self::RanOut(who, house) => (Deed::OutOfWood(who), house),
            Self::Lent(from, to, house) => (Deed::LentWood(from, to), house),
        };
        Some((deed, game.world.obstacles.get(house)?.centre.xz()))
    }
}
