// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::Game;
use crate::ledger::Deed;
use glam::{Vec2, Vec3Swizzles};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DriftEvent {
    /// The sea left a thing on the sand.
    Beached(usize),
    /// The sea took a thing back, off a beach or out of the whale.
    Taken(usize),
    /// Somebody set a piece in its place on the whale, and whether the
    /// rover had brought it: who, what.
    Placed(usize, usize, bool),
    /// The rover knocked a piece out of it, or pulled it out.
    Dislodged(usize),
    /// The last rib or eye went on: who.
    Whole(usize),
}

impl DriftEvent {
    pub(in crate::game) fn history(self, game: &Game) -> Option<(Deed, Vec2)> {
        let at = |i: usize| game.items[i].pos.xz();
        Some(match self {
            Self::Beached(i) => (Deed::Beached(i), at(i)),
            Self::Taken(i) => (Deed::SeaTook(i), at(i)),
            Self::Placed(p, i, true) => (Deed::BroughtWrack(p, i), at(i)),
            Self::Placed(p, i, false) => (Deed::SetWrack(p, i), at(i)),
            Self::Dislodged(i) => (Deed::Dislodged(i), at(i)),
            Self::Whole(p) => (Deed::WhaleWhole(p), game.people[p].at()),
        })
    }
}
