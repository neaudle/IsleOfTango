// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A rover left standing. Finding out two hundred and forty times a second
//! that it is still where it was is most of what a quiet island costs, so one
//! that has come to rest is left alone until something about it changes: the
//! pedals, what leans on it, or the ground and the water it stands in.

use super::{Controls, Rover};
use crate::world::World;
use glam::{Quat, Vec3};

/// Slower than this it is not going anywhere, m/s and rad/s, and it has to
/// have been for so long, s.
const STILL: f32 = 0.004;
const SETTLED: f32 = 1.0;
/// A change this big in what leans on it wakes it, N and N m.
const NUDGE: f32 = 3.0;
const TURN: f32 = 1.0;
/// How often it feels for the ground under it, s, and how much of a change
/// there it takes notice of, m.
const FEELS: f32 = 1.0;
const SHIFT: f32 = 0.002;

#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct Rest {
    /// Seconds without stirring.
    quiet: f32,
    asleep: bool,
    /// What leaned on it when it dropped off, and what the ground was like.
    leans: (Vec3, Vec3),
    /// Where it stood. Somebody may have picked it up since.
    stood: (Vec3, Quat),
    ground: Vec<f32>,
    feels: f32,
    /// How many things lie about it, once every one of them is asleep too
    /// (`cargo::forces`).
    pub(crate) bears: Option<usize>,
}

impl Rover {
    /// All that lies on it has dropped off as well. What sleeps pushes on
    /// nothing, and it is taken to bear what it bore.
    pub(crate) fn bears_the_same(&mut self, things: usize) {
        self.rest.bears = Some(things);
        self.push += self.rest.leans.0;
        self.twist += self.rest.leans.1;
    }

    /// Whether it has come to rest, and is being left as it is.
    pub fn at_rest(&self) -> bool {
        self.rest.asleep
    }

    /// It is not at rest, or something has been done to it that no force will
    /// tell it about.
    pub(crate) fn stir(&mut self) {
        self.rest = Rest::default();
    }

    /// Two that are joined drop off together, and wake together.
    pub(crate) fn rests_with(&mut self, other: &mut Rover) {
        if self.at_rest() != other.at_rest() {
            self.stir();
            other.stir();
        }
        let quiet = self.rest.quiet.min(other.rest.quiet);
        (self.rest.quiet, other.rest.quiet) = (quiet, quiet);
    }

    /// Something is holding it up: four wheels, or with fewer than that whatever it is down on.
    fn borne(&self) -> bool {
        self.grounded_wheels() >= 4 || self.spec.tyres().count() < 4 && (self.scraping || self.rest.asleep)
    }

    /// The firm ground under each wheel.
    fn underfoot(&self, world: &World) -> Vec<f32> {
        (0..self.wheels.len()).map(|i| self.hub(i)).map(|p| world.footing(p.x, p.z).0).collect()
    }

    /// Wet to the axles, it is the water's to move.
    fn dry(&self, world: &World) -> bool {
        world.water_level(self.pos.x, self.pos.z) < self.pos.y - self.spec.ride_height() * 0.5
    }

    /// Whether it can be left as it is for this step.
    pub(super) fn rests(&mut self, world: &World, input: &Controls, dt: f32) -> bool {
        // Even with the front rack stationary the rear hubs may still
        // be swinging between a turn and a crab walk.
        let steering = input.steer != 0.0 && self.spec.can_crab();
        let handled = steering || input.throttle != 0.0 || self.throttle.abs() > 1e-3 || (input.steer - self.steer / self.spec.lock).abs() > 0.01 || self.hauled || self.alight() > 0.0 || self.springs();
        let moving = self.vel.length_squared().max(self.ang.length_squared()) > STILL * STILL;
        if handled || moving || !self.borne() {
            self.stir();
            return false;
        }
        self.rest.quiet += dt;
        if self.rest.asleep {
            let (push, twist) = self.rest.leans;
            self.rest.feels -= dt;
            let mut same = self.rest.stood == (self.pos, self.rot) && (self.push - push).length() < NUDGE && (self.twist - twist).length() < TURN;
            if same && self.rest.feels <= 0.0 {
                self.rest.feels = FEELS;
                let now = self.underfoot(world);
                same = self.dry(world) && now.iter().zip(&self.rest.ground).all(|(a, b)| (a - b).abs() < SHIFT);
            }
            if same {
                (self.push, self.twist) = (Vec3::ZERO, Vec3::ZERO);
                return true;
            }
            self.stir();
        } else if self.rest.quiet > SETTLED && self.dry(world) {
            self.rest = Rest { quiet: self.rest.quiet, asleep: true, leans: (self.push, self.twist), stood: (self.pos, self.rot), ground: self.underfoot(world), feels: FEELS, bears: None };
            (self.vel, self.ang) = (Vec3::ZERO, Vec3::ZERO);
            (self.push, self.twist) = (Vec3::ZERO, Vec3::ZERO);
            (self.knock, self.scraping, self.braking) = (0.0, false, false);
            return true;
        }
        false
    }
}
