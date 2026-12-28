// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WallEvent {
    /// A cooler went through a board wall: which hole.
    Broke(usize),
    /// The keeper of a wall found out about the hole in it.
    Noticed(usize),
    /// A hole has been boarded over.
    Mended(usize),
}

impl WallEvent {
    /// Damage and repairs are written down at the wall itself (`walls.rs`).
    pub(in crate::game) fn history(self, _: &crate::game::Game) -> Option<(crate::ledger::Deed, glam::Vec2)> {
        None
    }
}
