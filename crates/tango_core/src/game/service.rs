// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::events::ServiceEvent::{ChargerOff, ChargerOn, JettyPower, Refitted, Tuned};
use super::{Event, Game};
use crate::cargo::ItemKind;
use crate::island;
use crate::setup::{self, Dial};
use glam::{Vec2, Vec3Swizzles};

/// Yard charger power, W.
const CHARGER_W: f32 = 3600.0;
/// How fast the drum on a workshop's wall fills a generator, ml/s.
const POURS: f32 = 45.0;

impl Game {
    /// When the battery will be full, if it is on a charger now.
    pub fn charged_at(&self) -> Option<f64> {
        let r = &self.rover;
        let apart = if r.spec.pack_apart() { crate::power::PACK_WH - self.kit.pack_wh } else { 0.0 };
        let wants = (r.spec.battery_wh - r.battery_wh).max(0.0) + apart.max(0.0);
        self.charging.then(|| self.clock + (wants / CHARGER_W * 3600.0) as f64 * super::TIME_RATE)
    }

    /// Parked at a live charging post, where the spanners hang.
    pub fn at_post(&self) -> bool {
        !self.rover.tipped() && self.parked_at_charger()
    }

    /// Identify the local beacon even when charging inside the workshop.
    /// This only associates a signal with the yard, never grants power.
    pub fn charging_from(&self, post: Vec2) -> bool {
        self.charging && post.distance(self.rover.pos.xz()) < 35.0
    }

    /// A workshop's drum is filling the generator's tank.
    pub fn filling(&self) -> bool {
        let r = &self.rover;
        r.spec.generator && !r.engine.on && r.engine.revs == 0.0 && self.kit.fuel_ml < crate::engine::TANK_ML && self.parked() && self.world.hall_at(r.pos.xz()).is_some()
    }

    fn parked_at_charger(&self) -> bool {
        let here = self.rover.pos.xz();
        // A hall has a lead and the spanners wherever in it you stop.
        self.parked() && (self.world.hall_at(here).is_some() || self.world.places.iter().any(|p| (p.charger || (p.name == island::JETTY && self.jetty_power)) && p.pos.distance(here) < p.radius))
    }

    /// Put a spanner on one of the rover's settings and move it a hole.
    /// Only at a post, and only as far as the holes go.
    pub fn turn_dial(&mut self, dial: Dial, by: i8) -> bool {
        if !self.at_post() {
            return false;
        }
        let before = self.setup;
        if !self.setup.turn(dial, by) {
            return false;
        }
        self.bench_from.get_or_insert(before);
        self.fitting = true;
        self.events.push(Event::Service(Tuned(dial)));
        true
    }

    /// With the spanners out at a post, bent wheels are trued one at a time.
    pub fn true_wheels(&mut self, dt: f32) {
        if self.at_post() {
            self.rover.true_wheel(0.07 * dt);
        }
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
        // A second pack wired apart has its turn once the battery is full.
        let apart = if r.spec.pack_apart() { crate::power::PACK_WH } else { 0.0 };
        let below = |full: f32| r.battery_wh < r.spec.battery_wh * full || self.kit.pack_wh < apart * full;
        let at_charger = self.parked_at_charger() && (below(0.985) || self.charging && below(1.0));
        if at_charger != self.charging {
            self.charging = at_charger;
            self.events.push(if at_charger { Event::Service(ChargerOn) } else { Event::Service(ChargerOff) });
        }
        if self.charging {
            let (cap, gives) = (self.rover.spec.battery_wh, CHARGER_W * self.beat / 3600.0);
            // Even the idle camera can leave the main pack a fraction
            // short every step. Pass the rest of this step to the spare.
            let main = (cap - self.rover.battery_wh).clamp(0.0, gives);
            self.rover.battery_wh += main;
            if apart > 0.0 {
                self.kit.pack_wh = (self.kit.pack_wh + (gives - main)).min(apart);
            }
        }
        // The hose off the drum reaches the bay. Nobody pours petrol into one that is running.
        if self.filling() {
            self.kit.fuel_ml = (self.kit.fuel_ml + POURS * self.beat).min(crate::engine::TANK_ML);
        }
        // Struts and axles creep to where the spanner left them.
        if self.fitting {
            self.fitting = setup::ease(&mut self.rover.spec, &self.setup.spec(), self.beat);
        }
        // Driving off is what makes a setup one to live with: write it down then.
        if let Some(from) = self.bench_from
            && !self.parked()
            && self.rover.speed().abs() > 0.5
        {
            self.bench_from = None;
            if from != self.setup {
                self.events.push(Event::Service(Refitted));
            }
        }
    }
}
