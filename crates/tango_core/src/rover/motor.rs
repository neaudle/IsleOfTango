// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The motor. The pedal asks for a speed, and the motor gives whatever it
//! takes to get there: a light foot creeps and holds the rover on a hill, a
//! heavy one has all of the torque. There are no gears and no modes. What it
//! gives turns to heat, and a motor worked beyond what it can shed goes weak
//! until it is let off.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Motor {
    /// Torque at standstill, N m at the wheels, all of them together.
    pub torque: f32,
    /// How fast the wheels turn with no torque left, rad/s.
    pub free: f32,
    /// What it wastes giving all of that torque, W.
    pub waste: f32,
    pub kg: f32,
}

/// How hard it goes after the speed it is asked for: all of its torque until
/// it is within one part in this many of top speed.
const EAGER: f32 = 9.0;
/// All of its torque up to this share of its free speed, and from there on as
/// much as the same power comes to.
const BASE: f32 = 0.32;
/// How hard it holds back when the pedal is only eased, against pulling away
/// and against braking the other way on the pedal.
const EASES: f32 = 0.3;
/// How much of its torque the lightest foot can call on. The rest comes with
/// the pedal, so that easing away does not throw what is on the bed.
const GENTLE: f32 = 0.35;
/// How much heat it takes to warm it, J per degree.
const WARMS: f32 = 22.0;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Drive {
    // Degrees above a nominal 20 C.
    rise: f32,
    // A tool's setting, never saved: how much stronger than its own the
    // motor is, so 0 is as it comes.
    #[serde(skip)]
    stronger: f32,
}

impl Drive {
    /// The air over the vent starts to waver above this, deg C. How it looks
    /// is `heat_view.rs` in the game.
    pub const HAZE: f32 = 50.0;
    /// It starts to go weak at this, and has least to give at the other.
    pub const HOT: f32 = 80.0;
    const HOTTEST: f32 = 105.0;
    /// What is left of it then.
    const LEAST: f32 = 0.4;

    /// How strong the motor is against what it should be, for trying a change
    /// out. It runs no hotter for it.
    pub fn strength(&self) -> f32 {
        1.0 + self.stronger
    }
    pub fn set_strength(&mut self, times: f32) {
        self.stronger = times.clamp(0.25, 4.0) - 1.0;
    }

    pub fn temperature(self) -> f32 {
        20.0 + self.rise
    }

    /// A tool for tests and playtests: as hot as this, deg C.
    pub fn heat_to(&mut self, celsius: f32) {
        self.rise = (celsius - 20.0).max(0.0);
    }

    /// Too hot to give all it has.
    pub fn limited(self) -> bool {
        self.temperature() > Self::HOT
    }

    /// The share of its torque that the heat leaves it.
    pub fn fade(self) -> f32 {
        let over = ((self.temperature() - Self::HOT) / (Self::HOTTEST - Self::HOT)).clamp(0.0, 1.0);
        1.0 - (1.0 - Self::LEAST) * over
    }

    /// Take in this many watts of waste for a step, with this much air past.
    pub(super) fn warm(&mut self, waste: f32, speed: f32, dt: f32) {
        self.rise += dt * (waste / WARMS - self.rise * (0.02 + 0.003 * speed.abs()));
    }

    /// The share of its standstill torque it gives with this much pedal,
    /// turning at this share of its free speed. Against the way it is
    /// turning is the brakes' business, and they do not go weak.
    pub(super) fn torque(self, pedal: f32, turning: f32) -> f32 {
        let wants = pedal - turning;
        if wants * turning < 0.0 {
            // Easing off a little is not standing on the brakes, but the
            // other way on the pedal is.
            let hard = if pedal * turning < 0.0 { 1.0 } else { EASES };
            return (wants * EAGER * hard).clamp(-hard, hard);
        }
        let limit = self.fade() * (GENTLE + (1.0 - GENTLE) * pedal.abs()) * (BASE / turning.abs().max(1e-3)).min(1.0);
        (wants * EAGER).clamp(-limit, limit)
    }
}
