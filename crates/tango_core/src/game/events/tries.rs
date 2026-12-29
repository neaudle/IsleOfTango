// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::Game;
use crate::ledger::Deed;
use glam::{Vec2, Vec3Swizzles};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TriesEvent {
    /// The rover got over something in the try-out yard for the first
    /// time: which of the world's trials.
    Cleared(usize),
}

impl TriesEvent {
    pub(in crate::game) fn history(self, game: &Game) -> Option<(Deed, Vec2)> {
        let Self::Cleared(k) = self;
        Some((Deed::TriedOut(crate::tries::number(&game.world.trials.all[k])?), game.rover.pos.xz()))
    }
}
