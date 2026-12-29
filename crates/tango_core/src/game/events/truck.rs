// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::Game;
use crate::ledger::Deed;
use glam::{Vec2, Vec3Swizzles};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TruckEvent {
    /// The rover saw the island truck close to for the first time.
    Met,
    /// Its driver has seen the rover at the roadside and is pulling up.
    Stopping,
    /// Somebody tied its rope to the rover: who.
    Roped(usize),
    /// And got it off again, at the end of the road.
    Unroped(usize),
    /// The rover braked against the rope until the knot slipped.
    LetGo,
}

impl TruckEvent {
    pub(in crate::game) fn history(self, game: &Game) -> Option<(Deed, Vec2)> {
        let here = game.rover.pos.xz();
        match self {
            Self::Roped(who) => Some((Deed::Roped(who), here)),
            Self::Met | Self::Stopping | Self::Unroped(_) | Self::LetGo => None,
        }
    }
}
