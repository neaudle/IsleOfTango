// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::Game;
use crate::ledger::Deed;
use glam::{Vec2, Vec3Swizzles};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GrimeEvent {
    /// The rover washed a filthy wall of somebody's: who, and which building.
    Washed(usize, usize),
    /// There was a sign under it: to which place, and on which building.
    Uncovered(usize, usize),
}

impl GrimeEvent {
    pub(in crate::game) fn history(self, game: &Game) -> Option<(Deed, Vec2)> {
        let (deed, ob) = match self {
            Self::Washed(who, ob) => (Deed::Washed(who), ob),
            Self::Uncovered(place, ob) => (Deed::Uncovered(place), ob),
        };
        Some((deed, game.world.obstacles.get(ob)?.centre.xz()))
    }
}
