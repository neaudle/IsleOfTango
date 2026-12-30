// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The player's rover: one rigid body on four sprung wheels.
//!
//! `RoverSpec` is the whole machine as a table of plain numbers, and nothing
//! else in the game knows any other. Change a number and it is a different
//! rover to drive, to load, to push and to look at.
//!
//! `drive` is the pedal, the rack, the springs and the tyres. `body` is the
//! box between them meeting the ground, the water and whatever stands about.

mod body;
mod drive;

use crate::cargo::RACK_FRONT;
use crate::game::DUSK;
use crate::touch::Tread;
use crate::world::{Surface, World};
use glam::{Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};

pub const GRAVITY: f32 = 9.81;
/// Physics step. The game runs four of these per 60 Hz frame.
pub const STEP: f32 = 1.0 / 240.0;

#[derive(Clone, Copy, Debug)]
pub struct WheelSpec {
    /// Top of the suspension strut, relative to the chassis origin.
    pub attach: Vec3,
    pub steers: bool,
}

#[derive(Clone, Debug)]
pub struct RoverSpec {
    pub mass: f32,
    /// Balance point relative to the chassis origin.
    pub balance: Vec3,
    /// Half size of the body box: x across, y up, z along.
    pub body_half: Vec3,
    /// Centre of the body box relative to the chassis origin.
    pub body_offset: Vec3,
    /// Front pair, then rear pair, the left one of each first.
    pub wheels: [WheelSpec; 4],
    pub wheel_radius: f32,
    /// Half the width of a tyre.
    pub tyre_half: f32,
    /// From the top of the strut to the hub with the wheel hanging, and how
    /// far up from there it can go, m.
    pub strut: f32,
    pub travel: f32,
    /// N/m, and N s/m going up and coming back down.
    pub spring: f32,
    pub bump: f32,
    pub rebound: f32,
    /// How hard the bar between a pair holds the two level, N/m.
    pub sway_bar: f32,
    /// What the motor pushes with from a standstill, N, and the most power
    /// it has once under way, W.
    pub pull: f32,
    pub power: f32,
    /// Flat out forwards, and in reverse, m/s.
    pub top: f32,
    pub top_reverse: f32,
    /// How much of the pull goes to the front pair, 0..1.
    pub front_share: f32,
    /// All four brakes together, N.
    pub brakes: f32,
    /// What its tyres hold, next to ordinary ones.
    pub grip: f32,
    /// Full lock, radians.
    pub lock: f32,
}

impl RoverSpec {
    /// The runabout everybody starts with: Chompy on the nose, a flat bed
    /// behind, fat tyres at the corners and more go than it looks.
    pub fn runabout() -> RoverSpec {
        let wheel = |x: f32, z: f32| WheelSpec { attach: Vec3::new(x, 0.0, z), steers: z < 0.0 };
        RoverSpec {
            mass: 26.0,
            balance: Vec3::new(0.0, -0.05, 0.01),
            body_half: Vec3::new(0.20, 0.11, 0.36),
            body_offset: Vec3::ZERO,
            wheels: [wheel(-0.28, -0.24), wheel(0.28, -0.24), wheel(-0.28, 0.24), wheel(0.28, 0.24)],
            wheel_radius: 0.14,
            tyre_half: 0.065,
            strut: 0.1,
            travel: 0.1,
            spring: 1750.0,
            bump: 78.0,
            rebound: 125.0,
            sway_bar: 550.0,
            pull: 215.0,
            power: 760.0,
            top: 12.5,
            top_reverse: 5.0,
            front_share: 0.45,
            brakes: 260.0,
            grip: 1.0,
            lock: 0.62,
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

    pub fn wheelbase(&self) -> f32 {
        self.wheels[2].attach.z - self.wheels[0].attach.z
    }

    pub fn inertia(&self) -> Vec3 {
        // A flat box with its weight out at the edges, where the wheels are.
        let half = self.body_half;
        let (w, h, l) = (half.x * 2.75, half.y * 2.0, half.z * 2.3);
        let k = self.mass / 12.0;
        Vec3::new(k * (h * h + l * l), k * (w * w + l * l), k * (w * w + h * h))
    }

    /// Height of the chassis origin above flat ground when parked.
    pub fn ride_height(&self) -> f32 {
        let sag = self.mass * GRAVITY / self.wheels.len() as f32 / self.spring;
        -self.wheels[0].attach.y + self.strut + self.wheel_radius - sag
    }

    /// How far the belly stands off flat ground, m.
    pub fn clearance(&self) -> f32 {
        self.ride_height() + self.body_offset.y - self.body_half.y
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Controls {
    /// -1 full reverse .. 1 full forward. Against the way it is rolling it
    /// is the brake.
    pub throttle: f32,
    /// -1 full left .. 1 full right.
    pub steer: f32,
    pub handbrake: bool,
    /// Arm boom: 1 extends, -1 retracts.
    pub reach: f32,
    /// Wrist turn viewed from above, positive clockwise.
    #[serde(default)]
    pub wrist: f32,
}

/// A sliding contact, in world space.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Skid {
    /// Top of the loose layer above the load-bearing contact.
    pub surface_point: Vec3,
    pub normal: Vec3,
    pub velocity: Vec3,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Wheel {
    /// Rad/s, positive rolling forward.
    pub spin: f32,
    /// Accumulated rotation, for drawing.
    pub angle: f32,
    pub compression: f32,
    pub steer: f32,
    /// Normal load, N.
    pub load: f32,
    /// How fast the tyre is sliding over the ground, m/s.
    pub slip: f32,
    pub skid: Option<Skid>,
    pub grounded: bool,
    pub surface: Surface,
    /// How much faster the tread runs than the ground under it, m/s.
    over: f32,
    /// How far the tread is bent, along the wheel and across it, m.
    bend: Vec2,
}

impl Default for Wheel {
    fn default() -> Self {
        Wheel {
            spin: 0.0,
            angle: 0.0,
            compression: 0.0,
            steer: 0.0,
            load: 0.0,
            slip: 0.0,
            skid: None,
            grounded: false,
            surface: Surface::Asphalt,
            over: 0.0,
            bend: Vec2::ZERO,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Rover {
    pub spec: RoverSpec,
    /// Fixed chassis origin, also used for saved position and velocity.
    pub pos: Vec3,
    pub rot: Quat,
    pub vel: Vec3,
    pub ang: Vec3,
    pub wheels: [Wheel; 4],
    /// Smoothed controls: what the machine is actually doing.
    pub throttle: f32,
    pub steer: f32,
    pub braking: bool,
    /// The lamp switch, if it has been set against what the dusk relay says.
    pub(crate) head_override: Option<bool>,
    pub odometer: f32,
    /// Share of the hull that is under water, 0..1.
    pub afloat: f32,
    /// Hardest knock in the last step, m/s into something solid.
    pub knock: f32,
    /// The hardest blow against something built in the last step: where,
    /// which way the wall faces, and how fast the rover closed on it, m/s.
    pub struck: Option<(Vec3, Vec3, f32)>,
    /// The body is touching the ground or a wall.
    pub scraping: bool,
    /// The arm is hauling on a hold, forwards (1) or backwards (-1): the
    /// wheels are let roll that way and held against the other.
    pub hauling: Option<f32>,
    /// What cargo and the arm are doing to the chassis this step: a force
    /// through the chassis origin, N, and a torque about it, N m.
    pub push: Vec3,
    pub twist: Vec3,
}

/// The part of the rover's state worth keeping between sessions.
#[derive(Serialize, Deserialize)]
pub struct RoverSave {
    pub(crate) head_override: Option<bool>,
    pub pos: [f32; 3],
    pub rot: [f32; 4],
    pub vel: [f32; 3],
    pub ang: [f32; 3],
    pub odometer: f32,
    #[serde(default)]
    motion: Motion,
}

// The bend in the treads sets the force on the next step, and pedal and rack
// take time to follow the driver's hands.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Motion {
    wheels: Vec<Wheel>,
    throttle: f32,
    steer: f32,
    braking: bool,
    // Forces applied after the chassis stepped, e.g. a resident lifting it.
    push: Vec3,
    twist: Vec3,
}

impl Rover {
    /// Parked on its wheels at a spot, facing `heading` (clockwise from north).
    pub fn parked(spec: RoverSpec, world: &World, at: Vec2, heading: f32) -> Rover {
        let n = world.normal(at.x, at.y);
        let rot = Quat::from_rotation_arc(Vec3::Y, n) * Quat::from_rotation_y(-heading);
        let pos = Vec3::new(at.x, world.height(at.x, at.y), at.y) + n * (spec.ride_height() + 0.02);
        Rover {
            spec,
            pos,
            rot,
            vel: Vec3::ZERO,
            ang: Vec3::ZERO,
            wheels: Default::default(),
            throttle: 0.0,
            steer: 0.0,
            braking: false,
            head_override: None,
            odometer: 0.0,
            afloat: 0.0,
            knock: 0.0,
            struck: None,
            scraping: false,
            hauling: None,
            push: Vec3::ZERO,
            twist: Vec3::ZERO,
        }
    }

    /// Velocity of the point of the machine that is at `p` in the world.
    pub fn point_vel(&self, p: Vec3) -> Vec3 {
        self.vel + self.ang.cross(p - self.pos)
    }
    pub fn centre_of_mass(&self) -> Vec3 {
        self.pos + self.rot * self.spec.balance
    }
    /// How fast its turning changes under a twist of so much, rad/s².
    pub fn turned_by(&self, twist: Vec3) -> Vec3 {
        self.rot * (self.rot.inverse() * twist / self.spec.inertia())
    }
    /// Something outside the rover pushes on it at `p`.
    pub fn shove(&mut self, p: Vec3, force: Vec3) {
        self.push += force;
        self.twist += (p - self.pos).cross(force);
    }

    pub fn forward(&self) -> Vec3 {
        self.rot * Vec3::NEG_Z
    }
    pub fn up(&self) -> Vec3 {
        self.rot * Vec3::Y
    }
    /// Speed along the nose, m/s.
    pub fn speed(&self) -> f32 {
        self.vel.dot(self.forward())
    }
    /// Clockwise from north, radians.
    pub fn heading(&self) -> f32 {
        let f = self.forward();
        f.x.atan2(-f.z)
    }
    pub fn grounded_wheels(&self) -> usize {
        self.wheels.iter().filter(|w| w.grounded).count()
    }
    /// On its side or its back.
    pub fn tipped(&self) -> bool {
        self.up().y < 0.35
    }
    /// In over its axles, and at the mercy of the water.
    pub fn swimming(&self) -> bool {
        self.afloat > 0.35
    }
    /// A wheel hub, in the rover's own frame.
    pub fn hub_local(&self, i: usize) -> Vec3 {
        self.spec.wheels[i].attach - Vec3::Y * (self.spec.strut - self.wheels[i].compression)
    }
    /// The same in the world.
    pub fn hub(&self, i: usize) -> Vec3 {
        self.pos + self.rot * self.hub_local(i)
    }
    /// The shape of a tyre, turned as its wheel is.
    fn tread(&self, steer: f32) -> Tread {
        Tread { radius: self.spec.wheel_radius, half: self.spec.tyre_half, axle: self.rot * (Quat::from_rotation_y(-steer) * Vec3::X) }
    }

    /// The dusk relay says it is dark.
    pub fn dusk(&self, sun: f32) -> bool {
        sun < DUSK
    }
    /// Whether the headlamps and the reversing light burn.
    pub fn lamps(&self, sun: f32) -> (bool, bool) {
        let speed = self.speed();
        let reverse = speed < -0.2 || (speed < 0.2 && self.throttle < -0.05);
        (self.head_override.unwrap_or(self.dusk(sun)), reverse)
    }

    pub fn save(&self) -> RoverSave {
        RoverSave {
            head_override: self.head_override,
            pos: self.pos.to_array(),
            rot: self.rot.to_array(),
            vel: self.vel.to_array(),
            ang: self.ang.to_array(),
            odometer: self.odometer,
            motion: Motion {
                wheels: self.wheels.to_vec(),
                throttle: self.throttle,
                steer: self.steer,
                braking: self.braking,
                push: self.push,
                twist: self.twist,
            },
        }
    }

    pub fn restore(&mut self, s: &RoverSave) {
        self.head_override = s.head_override;
        self.pos = Vec3::from(s.pos);
        // Like cargo, keep the exact orientation physics wrote. A second
        // normalization can round even a unit quaternion differently.
        let rot = Quat::from_array(s.rot);
        self.rot = if rot.is_normalized() { rot } else { rot.normalize() };
        self.vel = Vec3::from(s.vel);
        self.ang = Vec3::from(s.ang);
        self.odometer = s.odometer;
        for (wheel, saved) in self.wheels.iter_mut().zip(&s.motion.wheels) {
            *wheel = *saved;
        }
        self.throttle = s.motion.throttle;
        self.steer = s.motion.steer;
        self.braking = s.motion.braking;
        self.push = s.motion.push;
        self.twist = s.motion.twist;
    }
}
