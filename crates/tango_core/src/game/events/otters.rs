// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::Game;
use crate::ledger::Deed;
use glam::{Vec2, Vec3Swizzles};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OttersEvent {
    /// The rover came near enough to see the raft, the first time.
    MetOtters,
    /// One of them swam in for a look at the rover, the first time.
    Came,
}

impl OttersEvent {
    pub(in crate::game) fn history(self, game: &Game) -> Option<(Deed, Vec2)> {
        let here = game.rover.pos.xz();
        Some(match self {
            Self::MetOtters => (Deed::MetOtters, here),
            Self::Came => (Deed::OtterCame, here),
        })
    }
}
