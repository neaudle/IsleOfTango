// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Letting time go by. Most of what a step costs is wheels, springs and hull,
//! and a rover standing still has nothing for them to work out. So while its
//! driver waits, the island goes on a [`BEAT`] at a time, which is as often as
//! anybody out walking has a turn anyway (`people/pace.rs`). It is the same
//! island by the same rules: nothing is made up afterwards.
//!
//! Whatever still needs fine steps gets them. Loose things on the move and
//! people losing their feet have them inside the long turn, and the whole
//! island goes back to them when something is happening to the rover.

use super::{Game, TIME_RATE};
use crate::cargo;
use crate::people;
use crate::rover::{Air, Controls, STEP};
use crate::winch::Lever;
use glam::Vec3Swizzles;

/// Fine steps in a long turn.
const FINE: u32 = people::pace::EVERY;
/// Real seconds in a long turn.
pub const BEAT: f32 = FINE as f32 * STEP;
/// Island seconds that go by in one.
pub const TURN: f64 = BEAT as f64 * TIME_RATE;
/// How long the rover must have stood before it counts as at rest, s.
const STOOD: f32 = 0.5;
/// Somebody this near with their hands full may be about to touch it, m.
const HANDS: f32 = 6.0;
/// The truck this near may give it a shove, m.
const TRUCK: f32 = 9.0;

impl Game {
    /// Let one [`TURN`] of island time go by with nobody at the controls.
    pub fn wait_turn(&mut self) {
        // Once a second it stands on its own wheels again, so a rising tide
        // or ground giving way under it is not missed.
        if self.survey_timer >= BEAT && self.at_rest() {
            self.turn(&Controls::default(), BEAT);
        } else {
            for _ in 0..FINE {
                self.turn(&Controls::default(), STEP);
            }
        }
        // What was left over of the last frame is no part of this one.
        self.carry = 0.0;
    }

    /// The last of a wait, to `clock` or the step just past it.
    pub fn wait_out(&mut self, clock: f64) {
        while self.clock < clock {
            self.turn(&Controls::default(), STEP);
        }
        self.carry = 0.0;
    }

    /// Nothing is moving the rover, and nothing is about to.
    fn at_rest(&self) -> bool {
        let r = &self.rover;
        let near = |p: glam::Vec3, reach: f32| p.distance_squared(r.pos) < reach * reach;
        let reach = r.spec.reach() + 0.35;
        self.stood > STOOD
            && self.parked()
            && r.throttle == 0.0
            && !self.fitting
            && !self.arm.busy()
            && !self.washer.out
            && (self.winch.stowed() || self.winch.lever == Lever::Hold)
            && self.world.ground(r.pos.x, r.pos.z).water.is_none()
            && self.truck.as_ref().is_none_or(|t| t.rope.is_none() && !near(t.pos, TRUCK))
            && !self.people.iter().any(|p| p.outdoors() && near(p.pos, HANDS) && people::pace::hands_on(p))
            && !self.items.iter().any(|it| !it.carried && !it.asleep && near(it.pos, reach + it.half.length()) && it.vel.length() > 0.1)
    }

    /// The rover's and the loose things' share of a long turn.
    pub(super) fn rest_rover_and_cargo(&mut self, air: Air) {
        let r = &self.rover;
        let reach = r.spec.reach() + 0.35;
        // What lies against the rover or rides on it stays as it is with it.
        for it in self.items.iter_mut().filter(|it| !it.carried && !it.asleep) {
            it.asleep = it.pos.distance(r.pos) < reach + it.half.length();
        }
        if self.items.iter().any(|it| !it.carried && !it.asleep) {
            for _ in 0..FINE {
                cargo::forces(&mut self.items, &self.world, &mut [], STEP);
                cargo::integrate(&mut self.items, STEP);
            }
        }
        self.rover.rest(&self.world, BEAT, air);
    }

    /// How long the rover has stood where it is without a tremble.
    pub(super) fn track_rest(&mut self) {
        let r = &self.rover;
        let still = r.vel.length() < 0.03 && r.ang.length() < 0.05;
        self.stood = if still { self.stood + self.beat } else { 0.0 };
    }

    /// The next time the ferry does something for a rover waiting on it:
    /// the clock when it lands, if the rover is aboard and under way, and
    /// otherwise when it next leaves. True for a landing.
    pub fn ferry_due(&self) -> Option<(f64, bool)> {
        let deck = self.world.deck.as_ref()?;
        let minute = self.minute_of_day();
        if self.on_ferry() {
            if self.ferry.berth.is_none() {
                let left = if self.ferry.eastbound { 0.0 } else { crate::ferry::TURNAROUND };
                let since = crate::ferry::SAILINGS.iter().map(|s| minute - s - left).filter(|m| (0.0..crate::ferry::CROSSING).contains(m)).fold(f32::INFINITY, f32::min);
                // And the ramp comes down.
                return since.is_finite().then(|| (self.clock + ((crate::ferry::CROSSING + crate::ferry::RAMP - since) * 60.0) as f64, true));
            }
            return Some((self.clock + (self.ferry.leaves_in * 60.0) as f64, false));
        }
        // From a slip, when it is next lying there with the ramp down.
        let here = self.rover.pos.xz();
        let (run, axis) = (deck.run(), deck.axis());
        let west = deck.centre() - axis * deck.along();
        let east = [west, west + axis * run].iter().position(|slip| slip.distance(here) < AT_SLIP)? == 1;
        if self.ferry.berth == Some(east) {
            return None;
        }
        let arrives = crate::ferry::SAILINGS.iter().map(|s| s + crate::ferry::CROSSING + crate::ferry::RAMP + if east { 0.0 } else { crate::ferry::TURNAROUND });
        let wait = arrives.map(|m| (m - minute).rem_euclid(1440.0)).fold(f32::INFINITY, f32::min);
        Some((self.clock + (wait * 60.0) as f64, true))
    }
}

/// Close enough to a slip to be waiting for the boat, m.
const AT_SLIP: f32 = 60.0;
