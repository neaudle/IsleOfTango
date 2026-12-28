// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::Game;
use crate::ledger::Deed;
use glam::{Vec2, Vec3Swizzles};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MotionEvent {
    /// A hard knock, m/s.
    Knock(f32),
    Flooded,
    Recovered,
    /// Clear of the water, the drive has drained enough to run, badly.
    Woke,
    /// The last of the damp has left the drive.
    Dried,
    /// A hard knock left a mark in the paint.
    Scuffed,
}

impl MotionEvent {
    pub(in crate::game) fn history(self, game: &Game) -> Option<(Deed, Vec2)> {
        let here = game.rover.pos.xz();
        Some(match self {
            Self::Knock(v) if v >= 2.5 => {
                // One line for a rough stretch, not one for every stone.
                let recent = game.ledger.entries.last().is_some_and(|e| matches!(e.deed, Deed::Knock(_)) && game.clock - e.t < 900.0);
                if recent {
                    return None;
                }
                (Deed::Knock(v * 3.6), here)
            }
            Self::Flooded => (Deed::Flooded, here),
            Self::Recovered => (Deed::Recovered, here),
            Self::Woke => (Deed::DrainedOut, here),
            Self::Knock(_) | Self::Scuffed | Self::Dried => return None,
        })
    }
}
