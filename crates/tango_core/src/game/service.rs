// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::events::ServiceEvent::JettyPower;
use super::{Event, Game};
use crate::cargo::ItemKind;
use crate::island;
use glam::Vec2;

impl Game {
    /// The jetty charger works while a battery lies in its cradle.
    pub fn jetty_powered(&self) -> bool {
        self.jetty_power
    }

    pub(super) fn battery_in_cradle(&self) -> bool {
        let cradle = island::JETTY_CRADLE;
        let floor = self.world.height(cradle.x, cradle.y);
        self.items.iter().enumerate().any(|(i, it)| {
            it.kind == ItemKind::Battery
                && Vec2::new(it.pos.x, it.pos.z).distance(cradle) < island::CRADLE_REACH
                && (it.pos.y - floor).abs() < 0.3
                && it.vel.length() < 0.25
                && self.arm.held.is_none_or(|h| h.item != i)
        })
    }

    pub(super) fn check_jetty_power(&mut self) {
        let powered = self.battery_in_cradle();
        if powered != self.jetty_power {
            self.jetty_power = powered;
            self.events.push(Event::Service(JettyPower(powered)));
        }
    }
}
