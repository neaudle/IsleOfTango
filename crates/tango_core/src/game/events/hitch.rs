// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::Game;
use crate::ledger::Deed;
use glam::{Vec2, Vec3Swizzles};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HitchEvent {
    /// A wagon's bar dropped on the tail hook: which thing.
    Hitched(usize),
    /// The driver let it go.
    Unhitched(usize),
    /// The ring was wrenched off the hook.
    Jumped(usize),
}

impl HitchEvent {
    pub(in crate::game) fn history(self, game: &Game) -> Option<(Deed, Vec2)> {
        match self {
            Self::Hitched(i) => Some((Deed::HitchedUp(i), game.items[i].pos.xz())),
            Self::Jumped(i) => Some((Deed::JumpedHook(i), game.items[i].pos.xz())),
            Self::Unhitched(_) => None,
        }
    }
}
