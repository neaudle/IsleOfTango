// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover as a physical machine: one rigid body on four sprung wheels. Each
//! wheel finds the ground under it and pushes on it through a tyre that can
//! grip, slide or spin. Nothing here knows about roads or missions: handling
//! comes out of mass, geometry, the drive and whatever ground is underneath.
//!
//! One motor turns the back wheels through an open differential: both get
//! the same torque, so one that spins takes the pull off the other. Every
//! wheel has a brake.
//!
//! The build is data: a `Frame` makes a `RoverSpec`, so a longer chassis, a
//! second driven pair or a terrible idea is a different spec, not different
//! code.

use crate::cargo::RACK_FRONT;
use crate::game::DUSK;
use crate::power;
use crate::touch::{Tread, outside};
use crate::world::{Look, Obstacle, Surface, World};
use glam::{Mat3, Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};

pub const GRAVITY: f32 = 9.81;
/// Physics step. The game runs four of these per 60 Hz frame.
pub const STEP: f32 = 1.0 / 240.0;

/// Tyre tread stiffness, N per metre of tread deflection.
const TREAD_K: f32 = 14_000.0;
const TREAD_D: f32 = 40.0;
/// Rolling distance over which the tread forgets a deflection.
const RELAX: f32 = 0.08;
const BODY_K: f32 = 30_000.0;
const BODY_D: f32 = 260.0;
const WATER_DENSITY: f32 = 1000.0;

/// The steepest edge a wheel will be lifted over: how much of the way it
/// pushes has to be up along the strut.
const CLIMBABLE: f32 = 0.15;
/// A steep edge lifts a wheel in no time at all. This is as much of that as
/// the tyre passes on to the strut.
const STEEPEST: f32 = 0.5;
/// How much of a motion one contact of the body may take away in one step.
/// Several can bear on the same corner at once.
const SETTLES: f32 = 0.4;

#[derive(Clone, Copy, Debug)]
pub struct WheelSpec {
    /// Top of the suspension strut, relative to the chassis origin.
    pub attach: Vec3,
    pub steers: bool,
    pub driven: bool,
}

#[derive(Clone, Debug)]
pub struct RoverSpec {
    /// What all of the below was worked out from.
    pub frame: Frame,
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
    pub travel: f32,
    pub spring: f32,
    pub damper: f32,
    /// Torque at standstill, N m: a quarter of the motor's.
    pub stall_torque: f32,
    /// Wheel speed at which the motor has no torque left, rad/s.
    pub free_speed: f32,
    /// How hard the motor holds back with the throttle released, 0..1.
    pub drag_brake: f32,
    pub max_steer: f32,
    pub battery_wh: f32,
    /// Fraction of the body's volume that keeps water out.
    pub sealed: f32,
}

/// The two rails everything is bolted to, and where the axles go across them.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Frame {
    /// From the nose to the tail, m.
    pub length: f32,
    /// Between the two axles, m, the same way from the middle.
    pub wheelbase: f32,
    /// Between the middles of a pair of tyres, m.
    pub track: f32,
    /// Whether the motor turns the front pair, and the back pair.
    pub driven: [bool; 2],
    /// Half the height and half the width of a tyre, m.
    pub tyre: [f32; 2],
    /// The motor's torque and its top speed, against the first one's.
    pub pull: f32,
    pub speed: f32,
}

impl Default for Frame {
    /// The back pair drives. Pulling away, going uphill and a load on the
    /// deck all press it harder onto the road.
    fn default() -> Frame {
        Frame { length: 0.70, wheelbase: 0.44, track: 0.54, driven: [false, true], tyre: [0.13, 0.06], pull: 1.0, speed: 1.0 }
    }
}

impl RoverSpec {
    /// What the starter weighs, kg.
    pub(crate) const STOCK_KG: f32 = 26.0;
    /// And of what can be changed on it: a second differential and its shafts,
    /// the four tyres it has, and the motor.
    const SHAFTS_KG: f32 = 2.4;
    const TYRES_KG: f32 = 4.0;
    const MOTOR_KG: f32 = 3.6;

    /// Optical centre of the wide-angle lens on the right cheek, in the
    /// rover's own frame.
    pub fn lens(&self) -> Vec3 {
        let h = self.body_half;
        self.body_offset + Vec3::new(h.x - 0.038, h.y - 0.045, -h.z - 0.063)
    }

    /// The machine everybody starts with: Chompy on the nose of an open ladder
    /// frame, a slatted deck behind for whatever it picks up, and big soft
    /// tyres at the corners.
    pub fn starter() -> RoverSpec {
        Self::on(&Frame::default())
    }

    /// The machine a frame of this size makes. Everything else goes by the
    /// spec, so a longer frame or a second driven pair is only another `Frame`.
    pub fn on(frame: &Frame) -> RoverSpec {
        let (x, z) = (frame.track * 0.5, frame.wheelbase * 0.5);
        let wheel = |sx: f32, front: bool| WheelSpec {
            attach: Vec3::new(sx * x, 0.0, if front { -z } else { z }),
            steers: front,
            driven: frame.driven[!front as usize],
        };
        let stock = Frame::default();
        let [radius, half] = frame.tyre;
        // Against the first one: how much rubber there is, and how hard it is
        // to get turning.
        let rubber = radius * half / (stock.tyre[0] * stock.tyre[1]);
        let round = radius / stock.tyre[0];
        let shafts = if frame.driven[0] { Self::SHAFTS_KG } else { 0.0 };
        RoverSpec {
            frame: *frame,
            mass: Self::STOCK_KG * (0.6 + 0.4 * frame.length / stock.length) + shafts + Self::TYRES_KG * (rubber - 1.0) + Self::MOTOR_KG * (frame.pull - 1.0),
            // The wheels, the axles and the battery between the rails are the
            // heavy things, and hang below the deck.
            balance: Vec3::new(0.0, -0.03, 0.0),
            // Deck to battery tray. The nose stands just ahead of the tyres
            // and a hand off the road: what lies in the way is shoved along,
            // not driven up on.
            body_half: Vec3::new(0.20, 0.11, frame.length * 0.5),
            body_offset: Vec3::ZERO,
            wheels: vec![wheel(-1.0, true), wheel(1.0, true), wheel(-1.0, false), wheel(1.0, false)],
            wheel_radius: radius,
            wheel_inertia: 0.017 * rubber * round * round,
            strut: 0.10,
            travel: 0.09,
            spring: 2100.0,
            damper: 115.0,
            // Four tenths more pull at the road than the first one had, once
            // the bigger wheel is allowed for.
            stall_torque: 3.4 * 1.4 * 0.13 / 0.11 * frame.pull,
            free_speed: 66.0 * frame.speed,
            drag_brake: 0.45,
            max_steer: 0.62,
            battery_wh: power::OWN_WH,
            sealed: 0.22,
        }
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

    /// Where the lid rack starts and stops along the rover, from the middle of
    /// the body: all of the lid behind the arm.
    pub fn rack(&self) -> (f32, f32) {
        (RACK_FRONT - self.body_half.z, self.body_half.z)
    }

    /// Whether a point in the rover's own frame is on the lid or in the
    /// stack a load makes on it.
    pub fn over_lid(&self, p: Vec3) -> bool {
        let (o, h) = self.hull();
        (p.x - o.x).abs() < h.x + 0.05 && (p.z - o.z).abs() < h.z + 0.05 && p.y > 0.0 && p.y < h.y + 0.5
    }

    /// Allow for the bulge of the loaded sidewall.
    pub fn tyre_half(&self) -> f32 {
        self.frame.tyre[1]
    }

    pub fn inertia(&self) -> Vec3 {
        // A flat box with its weight out at the edges: the batteries hang
        // on the flanks and the wheels stand outside them.
        let half = self.body_half;
        let (w, h, l) = (half.x * 2.75, half.y * 2.0, half.z * 2.3);
        let k = self.mass / 12.0;
        Vec3::new(k * (h * h + l * l), k * (w * w + l * l), k * (w * w + h * h))
    }

    /// One pair of shafts on its own is good for less than the motor has:
    /// this much each, of what a wheel gets with all four at work.
    const ONE_PAIR: f32 = 1.7;

    /// Whether the motor turns all four wheels and not only one pair.
    pub fn all_driven(&self) -> bool {
        self.wheels.iter().all(|w| w.driven)
    }

    /// The torque a wheel is given at standstill, N m: the motor's, shared out
    /// over however many wheels it turns.
    pub fn pull(&self, wheel: usize) -> f32 {
        if !self.wheels[wheel].driven {
            0.0
        } else {
            self.stall_torque * if self.all_driven() { 1.0 } else { Self::ONE_PAIR }
        }
    }

    /// Height of the chassis origin above flat ground when parked.
    pub fn ride_height(&self) -> f32 {
        let sag = self.mass * GRAVITY / self.wheels.len() as f32 / self.spring;
        -self.wheels[0].attach.y + self.strut + self.wheel_radius - sag
    }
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

/// What passes between the front pair and the back for each rad/s one gets
/// ahead of the other, N m, and the most of it.
const COUPLING: f32 = 0.2;
const COUPLED: f32 = 7.0;
/// What an open differential passes to its slower wheel anyhow, N m: it is old
/// and full of cold grease.
const STIFF: f32 = 0.45;

/// The tyre the ground's rolling resistance is given for: its radius times
/// half its width, m².
const EASY: f32 = 0.11 * 0.05;

/// How well a tyre holds on this ground, and how hard it is to roll along it.
fn contact(surface: Surface, wet: f32, worn: f32) -> (f32, f32) {
    let (slick, heavy) = surface.wet();
    let (firmer, heavier) = surface.worn(worn, wet);
    (firmer * surface.grip() * (1.0 - slick * wet), heavier * surface.rolling() * (1.0 + heavy * wet))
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

/// The motor and what governs it. The pedal asks for a speed, and the motor
/// gives whatever it takes to get there: a light foot creeps and holds the
/// rover on a hill, and a heavy one has all of the torque until it is nearly
/// there. There are no gears and no modes to choose between.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Drive {
    /// The driver is asking for everything the motor has. It is held, never
    /// left on, so a save does not keep it.
    #[serde(skip)]
    pub boost: bool,
    /// And is getting it.
    #[serde(skip)]
    boosting: bool,
    // Shared drive electronics, degrees above a nominal 20 C.
    rise: f32,
    // Too hot for boost, until it has cooled a good way down again.
    #[serde(default)]
    tripped: bool,
    // A tool's setting, never saved: how much stronger than their own the
    // motors are, so 0 is as they come.
    #[serde(skip)]
    stronger: f32,
}

/// What boost adds: torque, and speed at the top.
const BOOST: f32 = 1.45;
const BOOST_SPEED: f32 = 1.3;
/// How hard it goes after the speed it is asked for: all of its torque until
/// it is within one part in this many of top speed.
const EAGER: f32 = 8.0;
/// All of its torque up to this share of its free speed, and from there on as
/// much as the same power comes to.
const BASE: f32 = 0.27;
/// The brakes on a wheel, against the motor's share for one.
const STOPS: f32 = 1.3;
/// What being driven past its rating puts into the windings, W, on top of the
/// ordinary losses: boost is for a hill or a dash, not for a journey.
const OVERDRIVEN: f32 = 150.0;
/// How much heat it takes to warm the drive, J per degree.
const WARMS: f32 = 28.0;
/// How quickly it follows the pedal, full travels a second.
const FOLLOWS: f32 = 12.0;
/// How quickly the wheels go over, rad/s.
const STEERS: f32 = 4.5;

impl Drive {
    /// How strong the motors are against what they should be, for trying a
    /// change out. They run no hotter for it: it stands for a better motor,
    /// not a harder-driven one.
    pub fn strength(&self) -> f32 {
        1.0 + self.stronger
    }
    pub fn set_strength(&mut self, times: f32) {
        self.stronger = times.clamp(0.25, 4.0) - 1.0;
    }

    pub fn temperature(self) -> f32 {
        20.0 + self.rise
    }

    /// The air over the drive's vent starts to waver above this, deg C:
    /// warmer than an empty cooler gets on the road, cooler than a loaded
    /// one runs on a climb. How it looks is `heat_view.rs` in the game.
    pub const HAZE: f32 = 50.0;

    /// A tool for tests and playtests: the drive as hot as this, deg C.
    pub fn heat_to(&mut self, celsius: f32) {
        self.rise = (celsius - 20.0).max(0.0);
        self.tripped = self.limited();
    }

    pub const RESET: f32 = 70.0;
    pub const TRIP: f32 = 80.0;

    fn exchange_heat(&mut self, losses: f32, shed: f32, dt: f32) {
        self.rise += dt * (losses / WARMS - self.rise * shed);
        self.tripped = self.limited();
    }

    pub fn limited(self) -> bool {
        self.temperature() >= if self.tripped { Self::RESET } else { Self::TRIP }
    }

    fn cutback(self) -> f32 {
        ((self.temperature() - Self::TRIP) / 20.0).clamp(0.0, 1.0)
    }

    /// Boost is on: asked for, and to be had.
    pub fn boosting(self) -> bool {
        self.boosting
    }

    /// What share of its standstill torque the motor gives, with this much
    /// pedal and turning at this share of its free speed.
    fn torque(self, throttle: f32, turning: f32) -> f32 {
        let (peak, top) = if self.boosting { (BOOST, BOOST_SPEED) } else { (1.0, 1.0) };
        let demand = throttle * top - turning;
        // Easing off a little is not standing on the brakes, but the other
        // way on the pedal is.
        if demand * turning < 0.0 {
            let hard = if throttle * turning < 0.0 { 1.0 } else { 0.35 };
            return (demand * EAGER * hard).clamp(-hard, hard);
        }
        let limit = peak + (0.35 - peak) * self.cutback();
        let limit = limit * (BASE * top / turning.abs().max(1e-3)).min(1.0);
        (demand * EAGER).clamp(-limit, limit)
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
    /// How much of the machine a push at `p` has to shift, kg, at the least:
    /// off to one side it turns out of the way instead.
    pub fn heft(&self, p: Vec3) -> f32 {
        1.0 / (1.0 / self.spec.mass + (p - self.centre_of_mass()).length_squared() / self.spec.inertia().min_element())
    }
    /// The same for a push one way only, along `n`.
    fn heft_along(&self, p: Vec3, n: Vec3) -> f32 {
        let arm = (p - self.centre_of_mass()).cross(n);
        1.0 / (1.0 / self.spec.mass + arm.dot(self.turned_by(arm)))
    }
    /// What a hard surface does to a point of the body sliding over it: the
    /// rub of it, for this grip and load. A step of friction may stop the
    /// slide but never turn it round, or pinned against a post it would shake
    /// itself harder and harder until it flew off.
    fn rub(&self, p: Vec3, vt: Vec3, grip: f32, load: f32, dt: f32) -> Vec3 {
        let speed = vt.length();
        if speed < 1e-5 {
            return Vec3::ZERO;
        }
        -vt * (grip * load / speed.max(0.25)).min(SETTLES * self.heft_along(p, vt / speed) / dt)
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
        let s = &self.spec;
        self.pos + self.rot * (s.wheels[i].attach - Vec3::Y * (s.strut - self.wheels[i].compression))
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
        power::budget(self.charge())
    }

    /// The dusk relay says it is dark.
    pub fn dusk(&self, sun: f32) -> bool {
        sun < DUSK
    }

    /// Dusk switch and reverse contact.Opposite throttle first brakes
    /// the rover. Keep the reversing light on while coasting backwards.
    pub fn lamps(&self, sun: f32) -> (bool, bool) {
        let live = self.lit();
        let speed = self.speed();
        let reverse = speed < -0.2 || (speed < 0.2 && self.throttle < -0.05);
        (live && self.head_override.unwrap_or(self.dusk(sun)), live && reverse)
    }

    /// Something upright and slimmer than the tub, standing in the side of
    /// it: where on the tub that is, how deep in, and the way out.
    fn meets_post(&self, ob: &Obstacle) -> Option<(Vec3, f32, Vec3)> {
        let (o, h) = self.spec.hull();
        let stout = ob.half.x.max(ob.half.z);
        // (Stones are for climbing, and the wheels and belly do that.)
        if stout > h.x || ob.half.y < 2.0 * stout {
            return None;
        }
        let back = self.rot.inverse();
        let middle = self.pos + self.rot * o;
        let level = middle.y.clamp(ob.centre.y - ob.half.y, ob.centre.y + ob.half.y);
        let q = back * (Vec3::new(ob.centre.x, level, ob.centre.z) - middle);
        let (side, end) = (h.x + stout - q.x.abs(), h.z + stout - q.z.abs());
        if q.y.abs() > h.y || side <= 0.0 || end <= 0.0 {
            return None;
        }
        let (depth, out) = if side < end { (side, Vec3::X * -q.x.signum()) } else { (end, Vec3::Z * -q.z.signum()) };
        Some((o + q.clamp(-h, h), depth, self.rot * out))
    }

    /// Move under the forces gathered on it. All contact arms were measured
    /// from the chassis origin. Integrate about the actual balance point.
    /// Gravity acts through it.
    fn integrate(&mut self, spec: &RoverSpec, mut force: Vec3, mut torque: Vec3, gravity: Vec3, dt: f32) {
        force -= self.vel * self.vel.length() * 0.12;
        let offset = self.rot * spec.balance;
        torque -= offset.cross(force - gravity);
        self.vel += self.ang.cross(offset) + force / spec.mass * dt;
        let inertia = spec.inertia();
        let m = Mat3::from_quat(self.rot);
        let world_inertia = m * Mat3::from_diagonal(inertia) * m.transpose();
        self.ang += world_inertia.inverse() * torque * dt;
        // What a spinning thing does to its own spin, taken from the end of
        // the step. Taken from the start it gains on itself, and a long
        // tumble down a mountain ends in numbers no save can hold.
        let w = m.transpose() * self.ang;
        let turning = inertia * w;
        let across = |v: Vec3| Mat3::from_cols(Vec3::new(0.0, v.z, -v.y), Vec3::new(-v.z, 0.0, v.x), Vec3::new(v.y, -v.x, 0.0));
        let held = Mat3::from_diagonal(inertia);
        let slope = held + (across(w) * held - across(turning)) * dt;
        self.ang = m * (w - slope.inverse() * (w.cross(turning) * dt));
        self.ang *= 1.0 - 0.15 * dt;
        let spin = self.ang.length();
        if spin > 1e-6 {
            self.rot = (Quat::from_axis_angle(self.ang / spin, spin * dt) * self.rot).normalize();
        }
        let moved = self.rot * spec.balance;
        self.pos += self.vel * dt + (offset - moved);
        self.vel -= self.ang.cross(moved);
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

    fn advance(&mut self, world: &World, input: &Controls, dt: f32, air: Air, still: bool) {
        let sun = air.light;
        let spec = self.spec.clone();
        let strength = self.drive.strength();
        let up = self.up();
        let fwd = self.forward();
        let speed = self.vel.dot(fwd);

        // The driver's hands: quick, but not instant.
        let want = input.throttle.clamp(-1.0, 1.0);
        self.throttle += (want - self.throttle).clamp(-FOLLOWS * dt, FOLLOWS * dt);
        // Less lock at speed, so a keyboard tap is not a spin.
        let lock = spec.max_steer / (1.0 + (speed / 4.0).powi(2));
        let want = input.steer.clamp(-1.0, 1.0) * lock;
        self.steer += (want - self.steer).clamp(-STEERS * dt, STEERS * dt);

        let live = !self.flooded;
        self.drive.boosting = self.drive.boost && live && !self.drive.limited() && self.battery_wh > 0.0;
        // A drive that has had water in it comes back weak and misses
        // beats, fewer and shorter as the last of the damp leaves it.
        let wetness = (self.damp / Rover::WAKES).min(1.0);
        self.cough = if self.damp > 0.0 { self.cough + dt } else { 0.0 };
        let beat = (self.cough * 7.3).sin() * (self.cough * 2.9).sin() + 0.35 * (self.cough * 17.0).sin();
        self.coughing = live && self.damp > 0.0 && beat > 1.05 - 0.8 * wetness;
        // A flat battery still crawls home.
        let power = if !live || self.coughing {
            0.0
        } else if self.battery_wh <= 0.0 {
            0.12
        } else {
            (1.0 - 0.4 * wetness) * power::vigour(self.volts)
        };
        let free_speed = spec.free_speed * power::pace(self.volts);
        // Parked: the motors hold the wheels.
        let slow = speed.abs() < 0.35;
        let parked = slow && (input.handbrake || (self.hauling.is_none() && self.throttle.abs() < 0.03 && input.throttle == 0.0));

        let gravity = Vec3::NEG_Y * (spec.mass * GRAVITY);
        let mut force = gravity + self.push;
        let mut torque = self.twist;
        self.push = Vec3::ZERO;
        self.twist = Vec3::ZERO;
        let mut losses = 0.0;
        // The motor draws straight on the battery. The camera and the lamps
        // share the converter.
        let fed = if live { self.fed() } else { 0.0 };
        let mut power_w = 0.0;
        let mut converter_w = 0.0;
        if !self.coughing && fed > 0.0 {
            converter_w += 9.0;
        }
        let mut hub_torque = 0.0;
        let mut knock = 0.0f32;
        let mut knock_at = None;
        let mut struck: Option<(Vec3, Vec3, f32)> = None;
        let mut scraping = false;
        let reach = spec.strut + spec.wheel_radius;
        // What stands close enough for any part of it to touch.
        let near: Vec<_> = world
            .solids_near(self.pos.x, self.pos.z)
            .filter(|_| !still)
            .filter(|ob| ob.to_local(self.pos).abs().cmple(ob.half * 1.1 + Vec3::splat(1.0)).all())
            .collect();
        let rot = self.rot;
        let tread = |steer: f32| Tread { radius: spec.wheel_radius, half: spec.tyre_half(), axle: rot * (Quat::from_rotation_y(-steer) * Vec3::X) };

        // Through an open differential the motor turns at the average of its wheels.
        let (sum, n) = self.wheels.iter().zip(&spec.wheels).filter(|(_, ws)| ws.driven).fold((0.0, 0.0f32), |(sum, n), (w, _)| (sum + w.spin, n + 1.0));
        let shaft = sum / n.max(1.0);
        for (i, ws) in spec.wheels.iter().copied().enumerate().filter(|_| !still) {
            let mut w = self.wheels[i];
            w.steer = w.bent + if ws.steers { self.steer } else { 0.0 };
            let top = self.pos + self.rot * ws.attach;
            // Find where the strut's line meets firm ground.
            let gap = |t: f32| {
                let p = top - up * t;
                (p.y - world.footing(p.x, p.z).0, p)
            };
            let (g0, _) = gap(0.0);
            let (g1, _) = gap(reach);
            let hit = if g0 <= 0.0 {
                Some(0.0)
            } else if g1 > 0.0 {
                None
            } else {
                let (mut a, mut ga, mut b, mut gb) = (0.0, g0, reach, g1);
                for _ in 0..3 {
                    let t = a + (b - a) * ga / (ga - gb);
                    let (g, _) = gap(t);
                    if g > 0.0 {
                        (a, ga) = (t, g);
                    } else {
                        (b, gb) = (t, g);
                    }
                }
                Some(a + (b - a) * ga / (ga - gb))
            };
            // Or on something standing there, if the spring lets the wheel
            // up over it. What it cannot get over is met further down.
            let round = tread(w.steer);
            let hub = |t: f32| top - up * (t - spec.wheel_radius);
            let mut hit = hit.map(|t| (t, None));
            for ob in &near {
                let (high, low) = (reach - spec.travel, hit.map_or(reach, |h| h.0));
                if low > high
                    && let Some((t, n)) = round.rests(ob, hub(high), hub(low))
                    && n.dot(up) > CLIMBABLE
                {
                    hit = Some((high + (low - high) * t, Some((n, ob.look))));
                }
            }
            let mut braked = false;
            let mut drive = power * if self.throttle.abs() > 0.02 {
                let turning = shaft / free_speed;
                let turn = self.drive.torque(self.throttle, turning);
                if turn * turning >= 0.0 {
                    spec.pull(i) * turn * strength
                } else {
                    // Against the way it is going: the brakes, on every wheel.
                    // A stronger motor comes with brakes to match.
                    braked = true;
                    let rel = w.spin / free_speed;
                    let hold = self.drive.torque(self.throttle, rel);
                    if hold * rel < 0.0 { spec.stall_torque * hold * strength * STOPS } else { 0.0 }
                }
            } else {
                -spec.drag_brake * spec.stall_torque * (w.spin / 5.0).clamp(-1.0, 1.0)
            };
            // A single pulse can spin the wheels past the speed that is asked
            // for and put the brakes on next step. Limit the impulse at the
            // shaft, leaving tyre forces to act below.
            if !braked && ws.driven && self.throttle.abs() > 0.02 {
                let target = self.throttle * free_speed * if self.drive.boosting { BOOST_SPEED } else { 1.0 };
                let limit = (target - shaft).abs() * spec.wheel_inertia / dt;
                drive = drive.clamp(-limit, limit);
            }
            // The handbrake works the rear wheels: locking the fronts at
            // speed would put a loaded rover on its nose.
            // Hauled on the arm with no throttle, a wheel is a ratchet.
            let ratchet = self.hauling.is_some_and(|way| slow && input.throttle == 0.0 && w.spin * way < -0.2);
            let mut resist: f32 = if parked || ratchet || (input.handbrake && ws.attach.z > 0.0) { 14.0 } else { 0.0 };

            let mut ground_torque = 0.0;
            w.skid = None;
            if let Some((t, on)) = hit {
                let squeeze = reach - t;
                let comp = squeeze.min(spec.travel);
                let p = match on {
                    Some((n, _)) => hub(t) - n * round.reach(n),
                    None => top - up * t,
                };
                let ground = world.ground(p.x, p.z);
                let n = on.map_or_else(|| world.normal(p.x, p.z), |on| on.0);
                let surface = if on.is_some_and(|on| on.1 == Look::Rock) { Surface::Rock } else { ground.surface };
                // The spring only pushes along its strut. The edge of a step
                // pushes back square to itself, so partly against the way
                // the wheel is going, and harder the steeper it is.
                let lean = if on.is_some() { n.dot(up).max(STEEPEST) } else { 1.0 };
                let r = p - self.pos;
                let v = self.vel + self.ang.cross(r);
                let vn = v.dot(n);
                // Spring, damper, and a hard stop when the travel runs out.
                let load = ((spec.spring * comp + 60_000.0 * (squeeze - comp) - spec.damper * vn - if squeeze > comp { 300.0 * vn } else { 0.0 }) / lean)
                    .clamp(0.0, spec.mass * GRAVITY * 12.0);
                if squeeze > comp && vn < -1.2 {
                    knock = knock.max(-vn * 0.5);
                    let others = (0..spec.wheels.len()).filter(|&j| j != i && self.wheels[j].grounded).count();
                    w.take(-vn, v.dot(self.rot * Vec3::X), others);
                }
                // The tyre's own axes on the ground.
                let aim = self.rot * (Quat::from_rotation_y(-w.steer) * Vec3::NEG_Z);
                let along = (aim - n * aim.dot(n)).normalize_or_zero();
                let across = along.cross(n);
                let roll = w.spin * spec.wheel_radius;
                let slide = Vec2::new(v.dot(along) - roll, v.dot(across));
                w.tread += (slide - w.tread * (roll.abs() / RELAX)) * dt;
                let mut f = -(w.tread * TREAD_K + slide * TREAD_D);
                let (grip, rolling) = contact(surface, air.wet, if on.is_some() { 0.0 } else { ground.worn });
                let (firm, heavy) = if on.is_some() { (1.0, 1.0) } else { ground.footing() };
                // A bigger wheel rolls out of its own rut more easily, and a
                // wider one does not sink so far into it.
                let (grip, rolling) = (grip * firm, rolling * heavy * EASY / (spec.wheel_radius * spec.tyre_half()));
                let limit = grip * load;
                // Braking unloads the back wheels. If they lock, even a
                // slight camber can swing the tail right round. Share the
                // available braking torque between motor and brake, leaving
                // some grip for steering. At parking speed allow full lock.
                if !slow && ws.attach.z * speed > 0.0 {
                    let direction = speed.signum();
                    let lateral = f.y.clamp(-limit, limit);
                    let budget = 0.95 * (limit * limit - lateral * lateral).sqrt() * spec.wheel_radius;
                    drive = direction * (drive * direction).max(-budget);
                    resist = resist.min(budget + drive * direction);
                }
                // Back wheels that spin let the tail go. Once under way the
                // motor eases off short of that and keeps the rover on its
                // line. Bogged down it digs, unless something like a current
                // is pushing it sideways, and boost lets the tail swing.
                if ws.driven && !braked && !self.drive.boosting {
                    let lateral = f.y.clamp(-limit, limit);
                    let holds = 0.82 * (limit * limit - lateral * lateral).sqrt() * spec.wheel_radius;
                    let pushed = (3.0 * lateral.abs() / limit.max(1.0)).min(1.0);
                    let spare = 1.0 + 4.0 * (1.0 - pushed) * (1.0 - (speed.abs() - 0.3) / 0.6).clamp(0.0, 1.0);
                    drive = drive.clamp(-holds * spare, holds * spare);
                }
                hub_torque += drive;
                let len = f.length();
                w.slip = 0.0;
                if len > limit {
                    // The tyre lets go: it slides, a little less grippy than it held.
                    f *= limit * 0.92 / len.max(1e-6);
                    w.tread = -f / TREAD_K;
                    w.slip = slide.length();
                    w.skid = Some(Skid { surface_point: Vec3::new(p.x, if on.is_some() { p.y } else { ground.height }, p.z), normal: n, velocity: along * slide.x + across * slide.y });
                }
                // Rolling resistance drags on the machine itself: soft ground
                // has to be pushed aside whether or not the wheel is turning.
                let v_along = v.dot(along);
                let drag = -rolling * load * (v_along / 0.25).clamp(-1.0, 1.0);
                let push = n * load + along * (f.x + drag) + across * f.y;
                force += push;
                torque += r.cross(push);
                ground_torque = -f.x * spec.wheel_radius;
                w.compression = comp;
                w.load = load;
                w.grounded = true;
                w.surface = surface;
            } else {
                w.compression = (w.compression - 1.5 * dt).max(0.0);
                w.load = 0.0;
                w.slip = 0.0;
                w.grounded = false;
                w.tread = Vec2::ZERO;
            }
            // Current follows torque. Even stalled hubs draw power.
            // The motor makes the same heat however many wheels share its work.
            // Brakes make theirs out at the wheels.
            if ws.driven && !braked && (!parked || self.throttle.abs() > 0.02) && spec.stall_torque > 0.0 {
                let share = if spec.all_driven() { 1.0 } else { 0.5 };
                let current = drive / (spec.stall_torque * strength);
                losses += 42.0 * share * current.powi(2);
            }
            let shaft_w = if ws.driven { drive * w.spin } else { 0.0 };
            if shaft_w > 0.0 {
                let motor_w = shaft_w / 0.8;
                // More hub speed needs more voltage. Ramp the converter
                // up to half free speed, losing up to 18 W per 100 W
                // delivered. Near stall, current losses dominate instead.
                let duty = (w.spin.abs() / (0.5 * spec.free_speed)).min(1.0);
                if self.drive.boosting {
                    losses += motor_w * 0.18 * duty;
                }
                power_w += motor_w;
            } else {
                power_w += shaft_w * 0.3;
            }
            w.spin += (drive + ground_torque) / spec.wheel_inertia * dt;
            let slow = resist / spec.wheel_inertia * dt;
            w.spin = if w.spin.abs() <= slow { 0.0 } else { w.spin - slow * w.spin.signum() };
            self.wheels[i] = w;
        }

        // What the shafts carry from one wheel to another.
        if spec.all_driven() {
            let ahead = (self.wheels[0].spin + self.wheels[1].spin - self.wheels[2].spin - self.wheels[3].spin) * 0.5;
            let step = (COUPLING * ahead).clamp(-COUPLED, COUPLED) * 0.5 / spec.wheel_inertia * dt;
            for (i, w) in self.wheels.iter_mut().enumerate() {
                w.spin += if i < 2 { -step } else { step };
            }
        }
        for (pair, ws) in self.wheels.chunks_exact_mut(2).zip(spec.wheels.chunks_exact(2)) {
            if ws[0].driven {
                let step = STIFF * ((pair[0].spin - pair[1].spin) / 3.0).clamp(-1.0, 1.0) / spec.wheel_inertia * dt;
                pair[0].spin -= step;
                pair[1].spin += step;
            }
        }
        for w in &mut self.wheels {
            w.angle = (w.angle + w.spin * dt) % std::f32::consts::TAU;
        }
        power_w += losses;
        let shed = 0.032 + 0.008 * speed.abs();
        let over = if self.drive.boosting && !still { OVERDRIVEN * self.throttle.abs() } else { 0.0 };
        self.drive.exchange_heat(losses + over, shed, dt);
        // The wiper is part of the camera.
        converter_w += self.glass.step(&self.wheels, fed > 0.0, dt, air.rain, speed.max(0.0));
        // Sense retarding torque at grounded hubs, including lift-off braking.
        // Two thresholds (m/s² equivalent) keep chatter out of the lamps.
        let retardation = -hub_torque * speed.signum() / (spec.wheel_radius * spec.mass);
        let threshold = if self.braking { 0.4 } else { 0.9 };
        self.braking = speed.abs() > 0.2 && (input.handbrake || retardation > threshold);

        // The body itself: corners and belly against ground, water and walls.
        let h = spec.body_half;
        let o = spec.body_offset;
        let volume = h.x * h.y * h.z * 8.0;
        let mut points = [(Vec3::ZERO, 0.0f32); 14];
        let mut k = 0;
        for sx in [-1.0, 1.0] {
            for sy in [-1.0, 1.0] {
                for sz in [-1.0, 1.0] {
                    points[k] = (o + Vec3::new(sx * h.x, sy * h.y, sz * h.z), 0.0);
                    k += 1;
                }
            }
        }
        points[8] = (o - Vec3::Y * h.y, 0.0);
        points[9] = (o + Vec3::Y * h.y, 0.0);
        for (i, ws) in spec.wheels.iter().enumerate() {
            points[10 + i] = (
                ws.attach - Vec3::Y * (spec.strut - self.wheels[i].compression),
                spec.wheel_radius,
            );
        }
        let mut wet = 0.0;
        // Where it meets what stands there: the point on the rover, how deep
        // in that is and the way out.
        let mut met: Vec<(Vec3, f32, Vec3)> = Vec::new();
        for (k, (local, radius)) in points.into_iter().take(if still { 0 } else { usize::MAX }).enumerate() {
            let r = self.rot * local;
            let p = self.pos + r;
            let v = self.vel + self.ang.cross(r);
            let is_wheel = radius > 0.0;
            let ground = world.ground(p.x, p.z);
            {
                // A wheel's hub rides above the ground on its tyre; only when
                // the rover is over on its side does the wheel itself land.
                let skid = if is_wheel { radius * 0.75 } else { 0.0 };
                let depth = ground.height - (p.y - skid);
                if depth > 0.0 {
                    scraping = true;
                    let firm = ground.hard - (p.y - skid);
                    if firm > 0.0 {
                        let n = world.normal(p.x, p.z);
                        let vn = v.dot(n);
                        let load = (BODY_K * firm - BODY_D * vn).clamp(0.0, spec.mass * GRAVITY * 20.0);
                        if vn < -1.2 {
                            if !is_wheel && -vn > knock {
                                knock_at = Some(local - self.rot.inverse() * n * 0.5);
                            }
                            if is_wheel {
                                self.wheels[k - 10].take(-vn, v.dot(self.rot * Vec3::X), 0);
                            }
                            knock = knock.max(-vn);
                        }
                        let vt = v - n * vn;
                        let rub = self.rub(p, vt, ground.surface.grip() * 0.8, load, dt);
                        let push = n * load + rub;
                        force += push;
                        torque += r.cross(push);
                    } else {
                        // Ploughing through the soft top layer.
                        // Wheels following in a track are spared it.
                        // One that rolls presses it down instead.
                        let thick = if is_wheel { 14.0 } else { 70.0 };
                        let drag = -v * thick *(depth / ground.surface.sink().max(0.01)).min(1.0);
                        force += drag;
                        torque += r.cross(drag);
                    }
                }
                if let Some(level) = ground.water
                    && !is_wheel
                {
                    // Eight corners share the body's buoyancy.
                    let under = ((level - p.y) / (h.y * 2.0)).clamp(0.0, 1.0);
                    if under > 0.0 && k < 8 {
                        wet += under / 8.0;
                        // Running water carries it along: it pushes on as
                        // much of it as is under and faces that way, and
                        // harder by the square of how fast it is going past.
                        // A quarter of the frame is open and lets it through.
                        let current = Vec3::new(ground.flow.x, 0.0, ground.flow.y);
                        let past = current - Vec3::new(v.x, 0.0, v.z);
                        let ends = past.normalize_or_zero().dot(self.rot * Vec3::NEG_Z).abs().min(1.0);
                        let side = h.y * (h.x * ends + h.z * (1.0 - ends * ends).sqrt()) * 0.75;
                        let shove = if current == Vec3::ZERO { Vec3::ZERO } else { past * (0.5 * WATER_DENSITY * 1.05 * side * under * past.length()) };
                        let v = v - current;
                        // The deeper the hull, the more of it there is to drag.
                        let cling = 122.0 * h.y * under;
                        let lift = Vec3::Y * (WATER_DENSITY * GRAVITY * volume * spec.sealed / 8.0 * under) - v * cling + shove;
                        force += lift;
                        torque += r.cross(lift);
                    }
                }
            }
            for ob in &near {
                // A wheel its spring has lifted over something only just
                // touches it: that is dealt with, and not to be paid twice.
                let (gap, n) = if is_wheel { tread(self.wheels[k - 10].steer).gap(ob, p) } else { outside(ob, p) };
                let gap = if is_wheel { gap + 0.004 } else { gap };
                if gap < 0.0 {
                    met.push((local, -gap, n));
                }
            }
        }
        // A post or a trunk goes in between one corner and the next.
        met.extend(near.iter().filter_map(|ob| self.meets_post(ob)));
        for (local, depth, n) in met {
            let r = self.rot * local;
            let v = self.vel + self.ang.cross(r);
            let vn = v.dot(n);
            let damping = (2.0 * SETTLES * self.heft_along(self.pos + r, n) / dt).min(900.0);
            let load = (40_000.0 * depth - damping * vn).clamp(0.0, spec.mass * GRAVITY * 25.0);
            if vn < -1.2 {
                // A wheel against a wall takes the corner of the tub with it.
                if -vn > knock {
                    // Towards whatever it hit: the mark goes on that face.
                    knock_at = Some(local - self.rot.inverse() * n * 0.5);
                }
                knock = knock.max(-vn);
                if n.y < 0.5 && struck.is_none_or(|s| -vn > s.2) {
                    struck = Some((self.pos + r, n, -vn));
                }
            }
            let vt = v - n * vn;
            let rub = self.rub(self.pos + r, vt, 0.5, load, dt);
            let push = n * load + rub;
            force += push;
            torque += r.cross(push);
            scraping = true;
        }
        // Water over the lid gets into the drive.
        self.draining = false;
        if wet > 0.92 {
            self.flooded = true;
            self.damp = 1.0;
        } else if self.damp > 0.0 && wet < Rover::DRAINS {
            // It runs out of the drain holes once the tub stands mostly
            // clear, and the rest dries: slower in rain, quicker with air
            // moving through the vent.
            self.draining = self.flooded;
            let pace = if self.flooded { 1.0 / Rover::DRAIN_S } else { (1.0 + 0.25 * speed.abs().min(4.0)) / Rover::DRY_S };
            self.damp = (self.damp - dt * pace * (1.0 - 0.5 * air.rain)).max(0.0);
            if self.damp <= Rover::WAKES {
                self.flooded = false;
            }
        }

        if still {
            (self.vel, self.ang) = (Vec3::ZERO, Vec3::ZERO);
        } else {
            self.integrate(&spec, force, torque, gravity, dt);
        }
        // Return the switch to automatic when daylight catches up.
        if self.head_override == Some(self.dusk(sun)) {
            self.head_override = None;
        }
        let (head, reverse) = self.lamps(sun);
        for (on, watts) in [(head, 12.0), (self.brake_lights(), 4.0), (reverse, 4.0)] {
            if on {
                converter_w += watts;
            }
        }
        power_w += converter_w;
        // The voltage follows the load about as quickly as a lamp dims.
        let ease = (dt / 0.1).min(1.0);
        let volts = power::under(self.charge(), power_w);
        self.volts += (volts - self.volts) * ease;
        self.rail += (power::rail(self.volts, converter_w) - self.rail) * ease;
        let draw = power_w * dt / 3600.0 + self.energy_error_wh;
        let next = (self.battery_wh - draw).clamp(0.0, spec.battery_wh);
        self.energy_error_wh = if next > 0.0 && next < spec.battery_wh {
            draw - (self.battery_wh - next)
        } else {
            0.0
        };
        self.battery_wh = next;
        self.power_w = power_w;
        self.odometer += self.vel.length() * dt;
        self.knock = knock;
        self.knock_at = knock_at;
        self.struck = struck;
        self.scraping = scraping;
    }
}
