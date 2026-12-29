// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::Game;
use crate::ledger::Deed;
use glam::{Vec2, Vec3Swizzles};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RacketEvent {
    /// The rover's engine got somebody out of bed: who.
    Woke(usize),
}

impl RacketEvent {
    pub(in crate::game) fn history(self, game: &Game) -> Option<(Deed, Vec2)> {
        let Self::Woke(p) = self;
        Some((Deed::KeptAwake(p), game.rover.pos.xz()))
    }
}
