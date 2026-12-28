// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::Game;
use crate::ledger::Deed;
use glam::Vec2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WinchEvent {
    /// The hook was thrown.
    Cast,
    /// It took hold: round something solid, or dug into the ground.
    Bit { fast: bool },
    /// It was pulled out of what held it.
    Tore,
    /// Slack let it drop free.
    Freed,
    /// Wound up short to a set hook, the drum stopped and holds.
    Short,
    /// It came home to the drum.
    Home,
    /// No charge left to turn the drum.
    Spent,
}

impl WinchEvent {
    pub(in crate::game) fn history(self, _: &Game) -> Option<(Deed, Vec2)> {
        None
    }
}
