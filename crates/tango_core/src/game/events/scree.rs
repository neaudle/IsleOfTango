// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::Game;
use crate::ledger::Deed;
use glam::{Vec2, Vec3Swizzles};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScreeEvent {
    /// The rain brought a stone down onto a road: which thing.
    Fell(usize),
    /// The rover got one off the carriageway.
    Cleared(usize),
}

impl ScreeEvent {
    pub(in crate::game) fn history(self, game: &Game) -> Option<(Deed, Vec2)> {
        Some(match self {
            Self::Fell(i) => (Deed::StoneFell(i), game.items[i].pos.xz()),
            Self::Cleared(i) => (Deed::StoneCleared(i), game.items[i].pos.xz()),
        })
    }
}
