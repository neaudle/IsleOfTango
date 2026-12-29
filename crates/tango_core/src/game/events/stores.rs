// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::Game;
use crate::ledger::Deed;
use glam::{Vec2, Vec3Swizzles};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StoresEvent {
    /// Somebody put credit in the stores book for the rover: who, how much.
    Paid(usize, u32),
    /// A part the depot sells was paid for: which thing, how much.
    Bought(usize, u32),
}

impl StoresEvent {
    pub(in crate::game) fn history(self, game: &Game) -> Option<(Deed, Vec2)> {
        Some(match self {
            Self::Paid(who, pay) => (Deed::Paid(who, pay), game.people[who].at()),
            Self::Bought(i, price) => (Deed::Bought(i, price), game.rover.pos.xz()),
        })
    }
}
