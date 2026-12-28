// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::Game;
use crate::ledger::Deed;
use glam::{Vec2, Vec3Swizzles};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TowEvent {
    /// The tail hook took a sled's ring: which thing.
    Hitched(usize),
    /// The driver let it go.
    CastOff(usize),
    /// The rope was hauled off the hook.
    Slipped(usize),
}

impl TowEvent {
    pub(in crate::game) fn history(self, game: &Game) -> Option<(Deed, Vec2)> {
        match self {
            Self::Hitched(i) => Some((Deed::Hitched(i), game.items[i].pos.xz())),
            Self::Slipped(i) => Some((Deed::Unhooked(i), game.items[i].pos.xz())),
            Self::CastOff(_) => None,
        }
    }
}
