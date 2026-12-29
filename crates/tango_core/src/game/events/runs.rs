// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::Game;
use crate::ledger::Deed;
use glam::{Vec2, Vec3Swizzles};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RunsEvent {
    /// A load the rover carried reached whoever was short of it: which run.
    Supplied(usize),
    /// One got there without the rover.
    Covered(usize),
}

impl RunsEvent {
    pub(in crate::game) fn history(self, game: &Game) -> Option<(Deed, Vec2)> {
        let (Self::Supplied(k) | Self::Covered(k)) = self;
        let run = &game.runs.all[k];
        let deed = match self {
            Self::Supplied(_) => Deed::Supplied(run.route.to, run.item),
            Self::Covered(_) => Deed::Covered(run.route.to, run.item),
        };
        Some((deed, run.route.into.at.xz()))
    }
}
