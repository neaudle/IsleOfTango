// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover as a physical machine: one rigid body on four sprung wheels.
//! Nothing here knows about roads or errands. How it handles comes out of its
//! weight, its shape, the parts it is made of and whatever is underneath.
//!
//! `spec` is what it is made of. `tyre`, `motor` and `power` are how those
//! parts behave, `running` puts them to work at each wheel, and `body` is the
//! box between them meeting the ground, the water and whatever stands about.

mod body;
pub mod motor;
pub mod power;
mod running;
pub mod spec;
pub mod tyre;

pub use motor::Drive;
pub use spec::{Build, RoverSpec};

use crate::game::DUSK;
use crate::touch::Tread;
use crate::world::{Look, Surface, World};
use body::{Bump, Forces};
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
    pub driven: bool,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Controls {
    /// -1 full reverse .. 1 full forward.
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
    /// How far a hard landing has knocked it out of true, radians. It
    /// steers that much to one side whatever the driver wants.
    #[serde(default)]
    pub bent: f32,
    tread: Vec2,
}

/// Coming down on a wheel faster than this bends it, m/s, and the worst it
/// could ever get.
const BENDS: f32 = 5.2;
const BENT: f32 = 0.16;

impl Wheel {
    /// The ground came up at it this hard while it was going `aside`, m/s,
    /// with this many others down to share it. The corner that lands alone
    /// comes off worst.
    fn take(&mut self, hard: f32, aside: f32, others: usize) {
        let over = hard * (1.0 - 0.06 * others as f32) - BENDS;
        let by = BENT * (1.0 - (-over / 7.0).exp());
        if by > self.bent.abs() {
            self.bent = by.copysign(aside);
        }
    }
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
            bent: 0.0,
            tread: Vec2::ZERO,
        }
    }
}

/// What the weather is doing to a machine this step.
#[derive(Clone, Copy, Debug, Default)]
pub struct Air {
    /// Sun height less whatever cloud and fog take away: lamps go by it.
    pub light: f32,
    /// How wet the ground under it is, 0..1.
    pub wet: f32,
    /// How hard it is raining on it, 0..1.
    pub rain: f32,
}

impl Air {
    /// A dry day with the sun at this height.
    pub fn dry(light: f32) -> Air {
        Air { light, wet: 0.0, rain: 0.0 }
    }
}

#[derive(Clone, Debug)]
pub struct Rover {
    pub drive: Drive,
    braking: bool,
    pub glass: crate::glass::Glass,
    pub(crate) head_override: Option<bool>,
    pub spec: RoverSpec,
    /// Fixed chassis origin, also used for saved position and velocity.
    pub pos: Vec3,
    pub rot: Quat,
    pub vel: Vec3,
    pub ang: Vec3,
    pub wheels: Vec<Wheel>,
    /// Smoothed controls: what the machine is actually doing.
    pub throttle: f32,
    pub steer: f32,
    /// The heading it is holding with nobody steering, radians.
    line: Option<f32>,
    pub battery_wh: f32,
    // Carry sub-ULP energy between ticks, especially for small accessories.
    energy_error_wh: f32,
    /// Electrical power being drawn from the battery right now, W.
    pub power_w: f32,
    /// What the batteries stand at under the load, V (`power.rs`).
    pub volts: f32,
    /// How well the converter feeds what is on it, 0..1.
    pub rail: f32,
    pub odometer: f32,
    /// Hardest knock in the last step, m/s into something solid.
    pub knock: f32,
    /// Where on the body that knock landed, in the rover's own frame, if
    /// it was the body and not a wheel that took it.
    pub knock_at: Option<Vec3>,
    /// The hardest blow against something built in the last step: where,
    /// which way the wall faces, and how fast the rover closed on it, m/s.
    pub struck: Option<(Vec3, Vec3, f32)>,
    /// The body is touching the ground or a wall.
    pub scraping: bool,
    /// The arm is hauling on a hold, forwards (1) or backwards (-1): the
    /// motors let the wheels roll that way and hold them against the other.
    pub hauling: Option<f32>,
    /// Water has reached the drive: nothing turns the wheels until it has
    /// drained (`damp`). The arm's own box is potted and goes on working.
    pub flooded: bool,
    /// How much water is still in the drive box, 0 dry .. 1 full. It only
    /// runs out with the tub mostly clear of the water. Above `Rover::WAKES`
    /// the drive is dead; below it the drive runs, weak and missing beats,
    /// until the last of the damp is gone.
    pub damp: f32,
    /// Water actually ran out of the flooded drive this step. A partial
    /// drain can stop if the tub settles back into the water.
    pub draining: bool,
    /// The damp drive has dropped out this instant: no torque, no lamps.
    pub coughing: bool,
    /// Where the damp drive is in its stumbling, s.
    cough: f32,
    /// What cargo and the arm are doing to the chassis this step: a force
    /// through the chassis origin, N, and a torque about it, N m.
    pub push: Vec3,
    pub twist: Vec3,
}

/// The part of the rover's state worth keeping between sessions.
#[derive(Serialize, Deserialize)]
pub struct RoverSave {
    #[serde(default)]
    pub drive: Drive,
    #[serde(default)]
    pub glass: crate::glass::Glass,
    pub(crate) head_override: Option<bool>,
    pub pos: [f32; 3],
    pub rot: [f32; 4],
    pub vel: [f32; 3],
    pub ang: [f32; 3],
    pub battery_wh: f32,
    pub odometer: f32,
    pub flooded: bool,
    #[serde(default)]
    pub damp: f32,
    #[serde(default)]
    motion: Motion,
}

// Wheel spin and tread deflection set the force on the next step. The
// steering rack and motors also take time to follow the driver's hands.
#[derive(Default, Serialize, Deserialize)]
struct Motion {
    wheels: Vec<Wheel>,
    throttle: f32,
    steer: f32,
    braking: bool,
    cough: f32,
    energy_error_wh: f32,
    volts: f32,
    rail: f32,
    // Forces applied after the chassis stepped, e.g. a resident lifting it.
    push: Vec3,
    twist: Vec3,
}

impl Rover {
    /// With this much water or less left in it the drive runs again, badly.
    pub const WAKES: f32 = 0.5;
    /// The drive box drains while less than this much of the tub is under.
    pub const DRAINS: f32 = 0.55;
    /// Seconds standing clear of the water before a drowned drive wakes.
    pub const DRAIN_S: f32 = 24.0;
    /// Seconds for a parked, woken drive to lose a whole boxful of damp:
    /// it has half of one left when it wakes.
    pub const DRY_S: f32 = 90.0;

    /// The drive has had water in it and is not whole yet.
    pub fn drying(&self) -> bool {
        !self.flooded && self.damp > 0.0
    }

    /// Parked on its wheels at a spot, facing `heading` (clockwise from north).
    pub fn parked(spec: RoverSpec, world: &World, at: Vec2, heading: f32) -> Rover {
        let n = world.normal(at.x, at.y);
        let rot = Quat::from_rotation_arc(Vec3::Y, n) * Quat::from_rotation_y(-heading);
        let pos = Vec3::new(at.x, world.height(at.x, at.y), at.y) + n * (spec.ride_height() + 0.02);
        Rover {
            drive: Drive::default(),
            glass: Default::default(),
            head_override: None,
            battery_wh: spec.battery_wh,
            pos,
            rot,
            vel: Vec3::ZERO,
            ang: Vec3::ZERO,
            wheels: vec![Wheel::default(); spec.wheels.len()],
            braking: false,
            throttle: 0.0,
            steer: 0.0,
            line: None,
            energy_error_wh: 0.0,
            power_w: 0.0,
            volts: power::rested(1.0),
            rail: 1.0,
            odometer: 0.0,
            knock: 0.0,
            knock_at: None,
            struck: None,
            scraping: false,
            hauling: None,
            flooded: false,
            damp: 0.0,
            draining: false,
            coughing: false,
            cough: 0.0,
            push: Vec3::ZERO,
            twist: Vec3::ZERO,
            spec,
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
    pub fn charge(&self) -> f32 {
        (self.battery_wh / self.spec.battery_wh).clamp(0.0, 1.0)
    }
    /// On its side or its back.
    pub fn tipped(&self) -> bool {
        self.up().y < 0.35
    }
    /// The wheel furthest out of true, if any is enough to notice.
    pub fn worst_wheel(&self) -> Option<usize> {
        let bent = |i: usize| self.wheels[i].bent.abs();
        (0..self.spec.wheels.len()).filter(|&i| bent(i) > 0.01).max_by(|&a, &b| bent(a).total_cmp(&bent(b)))
    }
    /// Bend the worst of the wheels back by this much, radians. True if that
    /// was the last of what was wrong with it.
    pub fn true_wheel(&mut self, by: f32) -> bool {
        let Some(i) = self.worst_wheel() else { return false };
        let w = &mut self.wheels[i];
        w.bent = w.bent.signum() * (w.bent.abs() - by).max(0.0);
        let done = w.bent.abs() <= 0.01;
        if done {
            w.bent = 0.0;
        }
        done
    }
    /// World position of a wheel hub, for drawing.
    pub fn hub(&self, i: usize) -> Vec3 {
        self.pos + self.rot * self.hub_local(i)
    }

    pub fn save(&self) -> RoverSave {
        RoverSave {
            pos: self.pos.to_array(),
            rot: self.rot.to_array(),
            vel: self.vel.to_array(),
            ang: self.ang.to_array(),
            drive: self.drive,
            glass: self.glass.clone(),
            head_override: self.head_override,
            battery_wh: self.battery_wh,
            odometer: self.odometer,
            flooded: self.flooded,
            damp: self.damp,
            motion: Motion {
                wheels: self.wheels.clone(),
                throttle: self.throttle,
                steer: self.steer,
                braking: self.braking,
                cough: self.cough,
                energy_error_wh: self.energy_error_wh,
                volts: self.volts,
                rail: self.rail,
                push: self.push,
                twist: self.twist,
            },
        }
    }

    pub fn restore(&mut self, s: &RoverSave) {
        self.pos = Vec3::from(s.pos);
        // Like cargo, keep the exact orientation physics wrote. A second
        // normalization can round even a unit quaternion differently.
        let rot = Quat::from_array(s.rot);
        self.rot = if rot.is_normalized() { rot } else { rot.normalize() };
        self.vel = Vec3::from(s.vel);
        self.ang = Vec3::from(s.ang);
        self.drive = s.drive;
        self.glass = s.glass.clone();
        self.head_override = s.head_override;
        self.battery_wh = s.battery_wh;
        self.odometer = s.odometer;
        self.flooded = s.flooded;
        self.draining = false;
        // A save from before the drive could dry out was simply drowned.
        self.damp = if s.flooded { s.damp.max(Rover::WAKES + 0.01) } else { s.damp.clamp(0.0, Rover::WAKES) };
        // A save from when there could be six had two more.
        self.wheels = s.motion.wheels.clone();
        self.wheels.resize(self.spec.wheels.len(), Wheel::default());
        self.throttle = s.motion.throttle;
        self.steer = s.motion.steer;
        self.braking = s.motion.braking;
        self.cough = s.motion.cough;
        self.energy_error_wh = s.motion.energy_error_wh;
        // A save from before the voltage could fall has none.
        (self.volts, self.rail) = if s.motion.volts > 0.0 { (s.motion.volts, s.motion.rail) } else { (power::rested(self.charge()), 1.0) };
        self.push = s.motion.push;
        self.twist = s.motion.twist;
    }

    pub fn brake_lights(&self) -> bool {
        self.braking && self.lit()
    }

    /// How fast the wheels are turning, km/h. It is all the rover knows of its
    /// speed: it counts the pair the motor leaves idle, as that does not spin.
    pub fn counted_kmh(&self) -> f32 {
        let idle = if self.spec.wheels[0].driven { 2 } else { 0 };
        (self.wheels[idle].spin + self.wheels[idle + 1].spin) * 0.5 * self.spec.wheel_radius * 3.6
    }

    /// How steeply the nose points up, degrees.
    pub fn pitch(&self) -> f32 {
        self.forward().y.clamp(-1.0, 1.0).asin().to_degrees()
    }

    /// Whether there is anything left in the battery.
    pub fn powered(&self) -> bool {
        self.battery_wh > 0.0
    }

    /// How well the converter feeds the camera and the lamps: 0 not at all, 1
    /// as they were made to be.
    pub fn fed(&self) -> f32 {
        if self.powered() { self.rail } else { 0.0 }
    }

    /// Its lamps, front and back, would burn if they were switched on.
    fn lit(&self) -> bool {
        !self.flooded && !self.coughing && self.powered()
    }

    /// How brightly its lamps burn at this many seconds, 1 as they should.
    /// Short of power they go dim and unsteady.
    pub fn lamplight(&self, t: f32) -> f32 {
        let fed = self.fed();
        fed * (1.0 - 0.35 * (1.0 - fed) * (0.5 + 0.5 * (t * 11.0).sin() * (t * 4.3).sin()))
    }

    /// The most it can draw before the motors go weak, W.
    pub fn budget(&self) -> f32 {
        self.spec.build.pack.budget(self.charge())
    }

    /// The dusk relay says it is dark.
    pub fn dusk(&self, sun: f32) -> bool {
        sun < DUSK
    }

    /// Dusk switch and reverse contact. Opposite throttle first brakes
    /// the rover. Keep the reversing light on while coasting backwards.
    pub fn lamps(&self, sun: f32) -> (bool, bool) {
        let live = self.lit();
        let speed = self.speed();
        let reverse = speed < -0.2 || (speed < 0.2 && self.throttle < -0.05);
        (live && self.head_override.unwrap_or(self.dusk(sun)), live && reverse)
    }

    /// Advance one physics step of `dt` seconds.
    pub fn step(&mut self, world: &World, input: &Controls, dt: f32, air: Air) {
        self.advance(world, input, dt, air, false);
    }

    /// Stand where it is for `dt` seconds, as long as they like: what is on
    /// goes on running, and what is warm or wet goes on cooling and drying.
    pub(crate) fn rest(&mut self, world: &World, dt: f32, air: Air) {
        self.advance(world, &Controls::default(), dt, air, true);
    }
}
