// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a rover is made of, and the machine that comes to. A `Build` is the
//! parts as they are bolted on. `RoverSpec::of` adds up what they weigh and
//! where everything ends up, and all the rest of the game goes by that, so a
//! different part is a different rover everywhere at once.

use super::motor::Motor;
use super::power::Pack;
use super::tyre::Tyre;
use super::{GRAVITY, WheelSpec};
use crate::cargo::RACK_FRONT;
use glam::Vec3;

/// What holds each wheel to the frame.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Springs {
    /// From the top of the strut to the hub with the wheel hanging, m, and
    /// how far up from there it can go.
    pub strut: f32,
    pub travel: f32,
    /// N/m, and N s/m going up and coming back down.
    pub rate: f32,
    pub bump: f32,
    pub rebound: f32,
    /// How hard the bar between a pair holds the two level, N/m.
    pub bar: f32,
}

/// Everything about a rover that a part can change.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Build {
    /// The rails from nose to tail, and from one axle to the other, m.
    pub length: f32,
    pub wheelbase: f32,
    /// Between the middles of a pair of tyres, m.
    pub track: f32,
    /// Whether the motor turns the front pair as well as the back one.
    pub front_driven: bool,
    pub tyre: Tyre,
    pub motor: Motor,
    pub springs: Springs,
    pub pack: Pack,
}

impl Default for Build {
    /// The machine everybody starts with. The back pair drives: pulling away,
    /// going uphill and a load on the bed all press it harder onto the road.
    fn default() -> Build {
        Build {
            length: 0.70,
            wheelbase: 0.44,
            track: 0.54,
            front_driven: false,
            tyre: Tyre { radius: 0.13, half: 0.06, hard: 1.0, loose: 1.0, kg: 1.0 },
            motor: Motor { torque: 21.0, free: 76.0, waste: 45.0, kg: 3.6 },
            springs: Springs { strut: 0.1, travel: 0.095, rate: 1750.0, bump: 72.0, rebound: 118.0, bar: 500.0 },
            pack: Pack { wh: 120.0, ohm: 0.076, kg: 4.0 },
        }
    }
}

#[derive(Clone, Debug)]
pub struct RoverSpec {
    /// What all of the below was worked out from.
    pub build: Build,
    pub mass: f32,
    /// Balance point relative to the fixed chassis origin, in local metres.
    pub balance: Vec3,
    /// Half size of the body box: x across, y up, z along.
    pub body_half: Vec3,
    /// Centre of the body box relative to the chassis origin.
    pub body_offset: Vec3,
    /// Front pair, then rear pair.
    pub wheels: Vec<WheelSpec>,
    pub wheel_radius: f32,
    pub wheel_inertia: f32,
    /// Strut length at full droop, from its top to the hub.
    pub strut: f32,
    /// Wheel speed at which the motor has no torque left, rad/s.
    pub free_speed: f32,
    pub max_steer: f32,
    pub battery_wh: f32,
}

impl RoverSpec {
    /// The machine everybody starts with: Chompy on the nose, a flat bed
    /// behind for whatever it picks up, and big soft tyres at the corners.
    pub fn starter() -> RoverSpec {
        Self::of(&Build::default())
    }

    pub fn of(build: &Build) -> RoverSpec {
        const STOCK_KG: f32 = 26.0;
        const BALANCE: Vec3 = Vec3::new(0.0, -0.03, 0.0);
        let stock = Build::default();
        let (x, z) = (build.track * 0.5, build.wheelbase * 0.5);
        let wheel = |sx: f32, front: bool| WheelSpec {
            attach: Vec3::new(sx * x, 0.0, if front { -z } else { z }),
            steers: front,
            driven: !front || build.front_driven,
        };
        let back = build.length * 0.5;
        // What each part weighs more than the one it takes the place of, and
        // where on the rover that is.
        let extra = [
            (15.0 * (build.length - stock.length), Vec3::ZERO),
            (if build.front_driven { 2.4 } else { 0.0 }, Vec3::new(0.0, -0.09, -z * 0.5)),
            (4.0 * (build.tyre.kg - stock.tyre.kg), Vec3::new(0.0, -0.08, 0.0)),
            (build.motor.kg - stock.motor.kg, Vec3::new(0.0, -0.06, back - 0.08)),
            (build.pack.kg - stock.pack.kg, Vec3::new(0.0, -0.05, 0.02)),
        ];
        let mass = STOCK_KG + extra.iter().map(|e| e.0).sum::<f32>();
        let Tyre { radius, half, .. } = build.tyre;
        RoverSpec {
            build: *build,
            mass,
            balance: (BALANCE * STOCK_KG + extra.iter().map(|&(kg, at)| at * kg).sum::<Vec3>()) / mass,
            // Bed to skid plate. The nose stands just ahead of the tyres
            // and a hand off the road: what lies in the way is shoved along,
            // not driven up on.
            body_half: Vec3::new(0.20, 0.11, back),
            body_offset: Vec3::ZERO,
            wheels: vec![wheel(-1.0, true), wheel(1.0, true), wheel(-1.0, false), wheel(1.0, false)],
            wheel_radius: radius,
            wheel_inertia: 0.017 * (half / stock.tyre.half) * (radius / stock.tyre.radius).powi(3),
            strut: build.springs.strut,
            free_speed: build.motor.free,
            max_steer: 0.62,
            battery_wh: build.pack.wh,
        }
    }

    /// Optical centre of the wide-angle lens on the right cheek, in the
    /// rover's own frame.
    pub fn lens(&self) -> Vec3 {
        let h = self.body_half;
        self.body_offset + Vec3::new(h.x - 0.038, h.y - 0.045, -h.z - 0.063)
    }

    /// The body box: its middle, in the rover's own frame, and half its size.
    pub fn hull(&self) -> (Vec3, Vec3) {
        (self.body_offset, self.body_half)
    }

    /// Nothing of it reaches further than this from the chassis origin, but
    /// for the wheels.
    pub fn reach(&self) -> f32 {
        self.body_half.length()
    }

    /// Where the bed starts and stops along the rover, from the middle of
    /// the body: all of it behind the arm.
    pub fn rack(&self) -> (f32, f32) {
        (RACK_FRONT - self.body_half.z, self.body_half.z)
    }

    /// Whether a point in the rover's own frame is on the bed or in the
    /// stack a load makes on it.
    pub fn over_lid(&self, p: Vec3) -> bool {
        let (o, h) = self.hull();
        (p.x - o.x).abs() < h.x + 0.05 && (p.z - o.z).abs() < h.z + 0.05 && p.y > 0.0 && p.y < h.y + 0.5
    }

    pub fn tyre_half(&self) -> f32 {
        self.build.tyre.half
    }

    pub fn inertia(&self) -> Vec3 {
        // A flat box with its weight out at the edges: the wheels stand
        // outside it.
        let half = self.body_half;
        let (w, h, l) = (half.x * 2.75, half.y * 2.0, half.z * 2.3);
        let k = self.mass / 12.0;
        Vec3::new(k * (h * h + l * l), k * (w * w + l * l), k * (w * w + h * h))
    }

    /// Whether the motor turns all four wheels and not only one pair.
    pub fn all_driven(&self) -> bool {
        self.wheels.iter().all(|w| w.driven)
    }

    /// The torque a wheel is given at standstill, N m: the motor's, shared
    /// out over however many wheels it turns.
    pub fn pull(&self, wheel: usize) -> f32 {
        let turned = self.wheels.iter().filter(|w| w.driven).count().max(1) as f32;
        if self.wheels[wheel].driven { self.build.motor.torque / turned } else { 0.0 }
    }

    /// The most the brake on one wheel can do, N m. The front pair has the
    /// larger ones: that is where the weight goes.
    pub fn brake(&self, wheel: usize) -> f32 {
        let share = if self.wheels[wheel].attach.z < 0.0 { 1.0 } else { 0.55 };
        share * 0.46 * self.mass
    }

    /// Height of the chassis origin above flat ground when parked.
    pub fn ride_height(&self) -> f32 {
        let sag = self.mass * GRAVITY / self.wheels.len() as f32 / self.build.springs.rate;
        -self.wheels[0].attach.y + self.strut + self.wheel_radius - sag
    }

    /// How far the belly stands off flat ground, m.
    pub fn clearance(&self) -> f32 {
        self.ride_height() + self.body_offset.y - self.body_half.y
    }

    /// Flat out on the level, m/s, as the wheels count it.
    pub fn top_speed(&self) -> f32 {
        self.free_speed * self.wheel_radius
    }
}
