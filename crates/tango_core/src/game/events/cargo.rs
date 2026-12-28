// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::Game;
use crate::ledger::Deed;
use crate::ledger::Whereabouts;
use glam::{Vec2, Vec3Swizzles};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CargoEvent {
    /// The claw took hold of a loose thing.
    Took(usize),
    /// The claw let a thing go on purpose.
    Released(usize),
    /// A thing was torn out of the claw.
    Slipped(usize),
    /// A thing lost in the water was fished out and put back where it belongs.
    FishedOut(usize),
    /// The claw closed on a lost thing for the first time: which errand.
    PickedUp(usize),
}

impl CargoEvent {
    pub(in crate::game) fn history(self, game: &mut Game) -> Option<(Deed, Vec2)> {
        let item_at = |i: usize| game.items[i].pos.xz();
        Some(match self {
            Self::Took(i) => (Deed::Lifted(i), item_at(i)),
            Self::Slipped(i) => (Deed::Slipped(i), item_at(i)),
            Self::FishedOut(i) => {
                if let Some(last) = game.ledger.last.get_mut(i) {
                    *last = Whereabouts::Loose;
                }
                (Deed::Fished(i), item_at(i))
            }
            Self::Released(_) | Self::PickedUp(_) => return None,
        })
    }
}
