// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::events::ServiceEvent::{ChargerOff, ChargerOn, JettyPower};
use super::{Event, Game};
use crate::cargo::ItemKind;
use crate::island;
use glam::{Vec2, Vec3Swizzles};

/// Yard charger power, W.
const CHARGER_W: f32 = 3600.0;
/// How quickly a bent wheel is trued at a post, rad/s.
const TRUES: f32 = 0.07;

impl Game {
    /// When the battery will be full, if it is on a charger now.
    pub fn charged_at(&self) -> Option<f64> {
        let r = &self.rover;
        let wants = (r.spec.battery_wh - r.battery_wh).max(0.0);
        self.charging.then(|| self.clock + (wants / CHARGER_W * 3600.0) as f64 * super::TIME_RATE)
    }

    /// Parked at a live charging post, where a bent wheel is put right.
    pub fn at_post(&self) -> bool {
        !self.rover.tipped() && self.parked_at_charger()
    }

    /// Identify the local beacon even when charging inside the workshop.
    /// This only associates a signal with the yard, never grants power.
    pub fn charging_from(&self, post: Vec2) -> bool {
        self.charging && post.distance(self.rover.pos.xz()) < 35.0
    }

    fn parked_at_charger(&self) -> bool {
        let here = self.rover.pos.xz();
        // A hall has a lead wherever in it you stop.
        self.parked() && (self.world.hall_at(here).is_some() || self.world.places.iter().any(|p| (p.charger || (p.name == island::JETTY && self.jetty_power)) && p.pos.distance(here) < p.radius))
    }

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

    pub(super) fn service_rover(&mut self) {
        let r = &self.rover;
        let below = |full: f32| r.battery_wh < r.spec.battery_wh * full;
        let at_charger = self.parked_at_charger() && (below(0.985) || self.charging && below(1.0));
        if at_charger != self.charging {
            self.charging = at_charger;
            self.events.push(if at_charger { Event::Service(ChargerOn) } else { Event::Service(ChargerOff) });
        }
        if self.charging {
            let (cap, gives) = (self.rover.spec.battery_wh, CHARGER_W * self.beat / 3600.0);
            self.rover.battery_wh = (self.rover.battery_wh + gives).min(cap);
        }
        if self.at_post() {
            self.rover.true_wheel(TRUES * self.beat);
        }
    }
}
