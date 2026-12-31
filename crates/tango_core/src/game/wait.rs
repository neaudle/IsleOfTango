// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Letting the time go by. There is no other sort of time for it: whoever is
//! waiting takes the same steps as ever and more of them to the second, so
//! what happens while they wait is what would have happened. Here is only
//! what they would want to know: what the day has coming, and what is worth
//! stopping for.

use super::{DAY, Game, sun_height};
use crate::people::Doing;
use glam::Vec3Swizzles;

/// What is to be seen coming at some hour, from where the rover stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ahead {
    /// The height of the sun, as `sun_height` has it.
    pub sun: f32,
    /// Where the sea will stand, m.
    pub tide: f32,
    /// How hard it will be raining, 0..1.
    pub rain: f32,
    /// How much of a gale there will be, 0..1.
    pub gale: f32,
    /// Whether the sands of the Strand will be out of the water.
    pub strand: bool,
}

/// Something nobody would want to sleep through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    /// The water has got to the wheels.
    Water,
    /// Somebody has come over to the rover.
    Neighbour,
}

impl Game {
    /// What this time on the island clock will be like.
    pub fn ahead(&self, clock: f64) -> Ahead {
        let tide = crate::tide::level(clock);
        Ahead {
            sun: sun_height((clock.rem_euclid(DAY) / 60.0) as f32),
            tide,
            rain: self.weather.rain(clock, self.rover.pos.xz()),
            gale: self.weather.gale(clock),
            strand: tide < crate::world::STRAND,
        }
    }

    /// What there is at the rover, if anything, that wants its driver awake.
    pub fn call(&self) -> Option<Call> {
        let r = &self.rover;
        let axle = (0..4).map(|i| r.hub(i).y).fold(f32::MAX, f32::min);
        if self.world.water_level(r.pos.x, r.pos.z) > axle - 0.5 * r.spec.wheel_radius() {
            return Some(Call::Water);
        }
        let here = |p: &crate::people::Resident| matches!(p.doing, Doing::ToRover | Doing::Righting(_) | Doing::ToPush | Doing::Pushing(_));
        self.people.iter().any(here).then_some(Call::Neighbour)
    }
}
