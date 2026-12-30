// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BinEvent {
    /// Chompy put this in the tool bin.
    In(usize),
    /// And took this out of it.
    Out(usize),
    /// The hammer came down here.
    Blow(glam::Vec3),
    /// It has knocked a bent wheel true: which one.
    Trued(usize),
}

impl BinEvent {
    /// What was made of it is written down where it was made (`walls.rs`).
    pub(in crate::game) fn history(self, _: &crate::game::Game) -> Option<(crate::ledger::Deed, glam::Vec2)> {
        None
    }
}
