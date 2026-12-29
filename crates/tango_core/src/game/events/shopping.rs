// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::Game;
use crate::ledger::Deed;
use glam::{Vec2, Vec3Swizzles};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShoppingEvent {
    /// The rover stopped somebody's shopping getting away, or brought it back: who, what.
    Saved(usize, usize),
}

impl ShoppingEvent {
    pub(in crate::game) fn history(self, game: &Game) -> Option<(Deed, Vec2)> {
        let Self::Saved(who, _) = self;
        Some((Deed::SavedDinner(who), game.rover.pos.xz()))
    }
}
