// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::Game;
use crate::ledger::Deed;
use crate::island;
use glam::Vec2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ServiceEvent {
    ChargerOn,
    ChargerOff,
    /// The jetty charger gained or lost its battery.
    JettyPower(bool),
}

impl ServiceEvent {
    pub(in crate::game) fn history(self, _: &Game) -> Option<(Deed, Vec2)> {
        Some(match self {
            Self::JettyPower(on) => (Deed::Cradle(on), island::JETTY_CRADLE),
            Self::ChargerOn | Self::ChargerOff => return None,
        })
    }
}
