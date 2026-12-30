// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::Game;
use crate::ledger::Deed;
use glam::{Vec2, Vec3Swizzles};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LidEvent {
    /// It has come off the Kettle and lies still: which thing.
    Landed(usize),
}

impl LidEvent {
    pub(in crate::game) fn history(self, game: &Game) -> Option<(Deed, Vec2)> {
        let Self::Landed(i) = self;
        Some((Deed::LidLanded(i), game.items[i].pos.xz()))
    }
}
