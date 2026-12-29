// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::Game;
use crate::ledger::Deed;
use glam::{Vec2, Vec3Swizzles};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ExplorationEvent {
    /// The rover reached a place for the first time.
    Found(usize),
    /// The rover came up to a signpost that had something new on it.
    Signpost(usize),
    /// It stood by while somebody talked about a place that was news to it: who, where.
    Overheard(usize, usize),
}

impl ExplorationEvent {
    pub(in crate::game) fn history(self, game: &Game) -> Option<(Deed, Vec2)> {
        let here = game.rover.pos.xz();
        Some(match self {
            Self::Found(place) => (Deed::Found(place), here),
            Self::Signpost(_) | Self::Overheard(..) => return None,
        })
    }
}
