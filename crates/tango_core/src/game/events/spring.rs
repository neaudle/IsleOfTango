// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::Game;
use crate::ledger::Deed;
use glam::Vec2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SpringEvent {
    /// The gap in the runnel came clear, and whether it was the rover's doing.
    Ran(bool),
    /// Something got stuck in it, and whether that was.
    Stopped(bool),
    /// The pool is warm for the first time.
    Warmed,
}

impl SpringEvent {
    pub(in crate::game) fn history(self, game: &Game) -> Option<(Deed, Vec2)> {
        let at = game.world.spring.as_ref()?.plan.gap;
        match self {
            Self::Ran(true) => Some((Deed::SpringFreed, at)),
            Self::Stopped(true) => Some((Deed::SpringStopped, at)),
            _ => None,
        }
    }
}
