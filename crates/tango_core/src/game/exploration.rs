// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::game::events::ExplorationEvent::{Found, Signpost};
use super::{Event, Game, SIGN_READ};
use crate::rover::{Air, Controls, Rover, STEP};
use glam::{Vec2, Vec3Swizzles};

impl Game {
    /// A tow back up is available even after stopping to try another way out.
    pub fn uphill_recovery(&self) -> bool {
        self.landing.is_some()
    }

    // Passing over a ledge on four wheels doesn't mean the brakes can
    // hold there, especially after half an hour of rain. Try the actual
    // suspension and tyres before unloading. Never advance the live rover.
    pub(super) fn tow_footing(&self, last: Vec2, heading: f32) -> Vec2 {
        let holds = |at: Vec2| {
            if self.world.ground(at.x, at.y).water.is_some()
                || self.world.deck.as_ref().is_some_and(|deck| deck.covers(at))
                || self.world.normal(at.x, at.y).y < 0.85
                || self.bot.as_ref().is_some_and(|bot| bot.at().distance(at) < 1.2)
                || self.items.iter().any(|item| !item.carried && item.pos.xz().distance(at) < 0.6 + item.half.xz().length())
            {
                return false;
            }
            let mut trial = Rover::parked(self.rover.spec.clone(), &self.world, at, heading);
            trial.tyres = self.rover.tyres;
            trial.battery_wh = self.rover.battery_wh;
            let start = trial.pos;
            let sky = self.sky_at(at);
            let air = Air { wet: sky.wet, rain: sky.rain, light: self.light_at(at) };
            for _ in 0..(0.5 / STEP) as usize {
                trial.step(&self.world, &Controls::default(), STEP, air);
                if trial.pos.distance(start) > 0.2 {
                    return false;
                }
            }
            trial.grounded_wheels() == 4 && trial.vel.length() < 0.05 && !trial.flooded
        };
        if holds(last) {
            return last;
        }
        // Search nearby, uphill first. Don't trade the ridge for a shelf
        // below it or send the driver to a distant checkpoint.
        let height = self.world.height(last.x, last.y);
        let uphill = -self.world.normal(last.x, last.y).xz().normalize_or(Vec2::Y);
        for radius in [1.5, 3.0, 6.0, 10.0] {
            for turn in [0, 1, -1, 2, -2, 3, -3, 4] {
                let dir = Vec2::from_angle(turn as f32 * std::f32::consts::FRAC_PI_4).rotate(uphill);
                let at = last + dir * radius;
                if self.world.height(at.x, at.y) >= height - 0.75 && holds(at) {
                    return at;
                }
            }
        }
        last
    }

    pub(super) fn survey(&mut self) {
        let here = self.rover.pos.xz();
        // Remember good footing every so often, for a recovery to return to.
        let r = &self.rover;
        let ground = self.world.ground(here.x, here.y);
        if ground.water.is_none() && r.grounded_wheels() == 4 && r.up().y > 0.85 && !r.flooded && r.vel.length() < 9.0 && !self.on_ferry() {
            // A steep loss of height between good footholds can end in a
            // perfectly level pocket. Give the driver room to manoeuvre there.
            let last = self.safe.0;
            let drop = self.world.height(last.x, last.y) - ground.height;
            // One wheel-touch halfway down a slide is not the landing yet.
            let sliding = r.throttle.abs() < 0.03 && r.vel.length() > 1.0;
            if self.landing.is_some() && sliding && drop > 0.45 * here.distance(last) {
                self.landing = Some(here);
            }
            let keep = match self.landing {
                Some(bottom) => drop > 1.0 && here.distance(bottom) < 30.0,
                None => drop > 3.0 && drop > 0.45 * here.distance(last),
            };
            if keep {
                self.landing.get_or_insert(here);
            } else {
                self.landing = None;
                self.safe = (here, r.heading());
            }
        }
        if let Some(i) = self.world.place_at(here)
            && self.found[i].is_none()
        {
            self.found[i] = Some(self.clock);
            self.events.push(Event::Exploration(Found(i)));
        }
        // Close enough to a signpost to read it.
        for (i, sign) in self.world.signs.iter().enumerate() {
            if sign.pos.distance(here) < SIGN_READ {
                let mut news = false;
                for f in &sign.fingers {
                    news |= !self.heard[f.place] && self.found[f.place].is_none();
                    self.heard[f.place] = true;
                }
                if news {
                    self.events.push(Event::Exploration(Signpost(i)));
                }
            }
        }
    }
}
