// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::Game;
use crate::ledger::Deed;
use glam::{Vec2, Vec3Swizzles};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FootballEvent {
    /// A goal: at which pitch, whether it went in off the rover, and how
    /// many of today's have.
    Scored(usize, bool, u32),
    /// The rover went off with the ball in the middle of a game: which pitch.
    Taken(usize),
    /// And brought it back.
    Returned(usize),
}

impl FootballEvent {
    pub(in crate::game) fn history(self, game: &Game) -> Option<(Deed, Vec2)> {
        let here = game.rover.pos.xz();
        Some(match self {
            // The first of the day is the one that gets remembered.
            Self::Scored(_, true, 1) => (Deed::ScoredGoal, here),
            Self::Scored(..) => return None,
            Self::Taken(_) => (Deed::TookBall, here),
            Self::Returned(_) => (Deed::BroughtBall, here),
        })
    }
}
