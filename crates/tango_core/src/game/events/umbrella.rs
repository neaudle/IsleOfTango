// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::Game;
use crate::ledger::Deed;
use glam::{Vec2, Vec3Swizzles};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UmbrellaEvent {
    /// The rover stopped somebody's umbrella getting away, or brought it back: who, what.
    Saved(usize, usize),
    /// Somebody is holding theirs over the rover: who.
    Sheltered(usize),
}

impl UmbrellaEvent {
    pub(in crate::game) fn history(self, game: &Game) -> Option<(Deed, Vec2)> {
        let deed = match self {
            Self::Saved(who, _) => Deed::SavedUmbrella(who),
            Self::Sheltered(who) => Deed::KeptDry(who),
        };
        Some((deed, game.rover.pos.xz()))
    }
}
