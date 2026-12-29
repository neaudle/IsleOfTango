// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Rubber tracks: a belt round the two wheels on each side (`kit.rs`).
//!
//! A belt ties its wheels together, so whichever of them the drive turns, all
//! of it pulls. It spreads the weight, so it rides up on soft ground, and it
//! bears on whatever comes up between the wheels. Nothing steers: a gear
//! between the belts drives one faster than the other, and the machine is
//! dragged round, on the spot if it has to be. That takes power, and more the
//! better the ground holds. The belts are heavy, and stiff to turn at speed.

use crate::rover::{Rover, RoverSpec};
use crate::world::Surface;
use glam::Vec3;

/// How fast it is asked to turn on full lock, rad/s, and how much faster than
/// that the belts have to run, for all that they slide.
const TURNS: f32 = 1.7;
const SLIDES: f32 = 1.45;
/// The most the steering gear can put between the belts, N m on each.
const GEAR: f32 = 24.0;
/// What it costs to bend a belt round its wheels, N m for each wheel: at any
/// speed, and for each rad/s.
const STIFF: f32 = 0.2;
const WHIPS: f32 = 0.01;
/// How much lower the drive is geared through the belts' own gear.
const LOWER: f32 = 1.5;
/// Where along a belt it is held down between the wheels.
pub(crate) const ROLLERS: [f32; 3] = [0.25, 0.5, 0.75];
/// How hard a roller pushes for each metre, N, and for each m/s.
pub(crate) const ROLLER_K: f32 = 9_000.0;
pub(crate) const ROLLER_D: f32 = 130.0;

/// How well a belt's footprint keeps it up on this ground, as `Tyres::contact`
/// reckons it, and what its ribs make of the grip there.
pub(crate) fn footprint(surface: Surface) -> (f32, f32) {
    match surface {
        Surface::Mud | Surface::Snow => (1.6, 1.2),
        Surface::Sand => (1.6, 1.0),
        Surface::Grass | Surface::Dirt | Surface::Gravel => (0.72, 1.0),
        _ => (0.0, 0.92),
    }
}

/// How hard a roller may rub for each m/s. A belt that is held still grips
/// harder: there is no light wheel behind it to set shaking. All six rubbing
/// much harder than that would shake the whole rover, at 240 steps a second.
pub(crate) fn rub(held: bool) -> f32 {
    if held { 500.0 } else { 300.0 }
}

impl RoverSpec {
    /// The belts are on, and have both pairs of wheels to go round.
    pub fn belted(&self) -> bool {
        self.belts && self.rolls()
    }

    /// How much lower the main drive is geared than it would be on wheels.
    pub fn reduction(&self) -> f32 {
        if self.belted() { LOWER } else { 1.0 }
    }
}

impl Rover {
    /// Tie each side's wheels together and drive one side against the other.
    /// `hold` keeps it from rolling off while it turns on the spot. Gives what
    /// the steering gear draws, W.
    pub(crate) fn run_belts(&mut self, power: f32, hold: bool, dt: f32) -> f32 {
        let inertia = self.spec.wheel_inertia * 2.0;
        let mut side = [0, 1].map(|s| {
            let spin = (self.wheels[s].spin + self.wheels[s + 2].spin) * 0.5;
            let drag = 2.0 * (STIFF + WHIPS * spin.abs()) / inertia * dt;
            spin - spin.clamp(-drag, drag)
        });
        let most = GEAR * power / inertia * dt;
        // Backing up, the tail goes where the driver points, as on wheels,
        // until it has rolled to a stop. Sliding back down a bank is not that.
        let speed = self.speed();
        if self.throttle < -0.05 && speed < 0.3 {
            self.astern = true;
        } else if self.throttle > 0.05 || (self.throttle.abs() < 0.03 && speed.abs() < 0.15) {
            self.astern = false;
        }
        let turn = self.steer / self.spec.max_steer * if self.astern { -TURNS } else { TURNS };
        let want = turn * 2.0 * self.spec.wheels[1].attach.x / self.spec.wheel_radius * SLIDES;
        let step = ((want - (side[0] - side[1])) * 0.5).clamp(-most, most);
        side[0] += step;
        side[1] -= step;
        if hold {
            let back = ((side[0] + side[1]) * 0.5).clamp(-most, most);
            side = side.map(|s| s - back);
        }
        for (i, w) in self.wheels[..4].iter_mut().enumerate() {
            w.spin = side[i % 2];
        }
        (step * inertia / dt * (side[0] - side[1])).max(0.0) / 0.7
    }

    /// Where a belt is held down by one of its rollers, in the rover's frame.
    pub(crate) fn roller(&self, side: usize, along: f32) -> Vec3 {
        let hub = |i: usize| self.spec.wheels[i].attach - Vec3::Y * (self.spec.strut - self.wheels[i].compression);
        hub(side).lerp(hub(side + 2), along) - Vec3::Y * self.spec.wheel_radius
    }
}
