// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover as a physical machine: one rigid body on four sprung wheels, or
//! six with the trailing axle on (`kit.rs`). Each wheel finds the ground under
//! it and pushes on it through a tyre that can grip, slide or spin. Nothing
//! here knows about roads or missions: handling comes out of mass, geometry,
//! the drive and whatever ground is underneath.
//!
//! One motor in the tail turns the front wheels or the back ones, and all
//! four once the second drive is on. The trailing axle brings a motor of its own. Each
//! pair is turned through an open differential: both wheels get the same
//! torque, so one that spins takes the pull off the other, unless the
//! differentials are locked. Every wheel has a brake. With the tracks on
//! (`belts.rs`) each side runs as one.
//!
//! The build is data (`RoverSpec`), so a different chassis, a higher load or
//! a terrible idea is a different spec, not different code.

use crate::engine::{self, Engine};
use crate::frame::{self, Frame};
use crate::game::DUSK;
use crate::gearing::{Controller, Gearbox, Gears};
use crate::loom::{Bus, Loom, Wire};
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
    /// How the frame has been cut: the body, the axles and the weight are made to it.
    pub frame: Frame,
    pub mass: f32,
    /// Balance point relative to the fixed chassis origin, in local metres.
    pub balance: Vec3,
    inertia_delta: Vec3,
    pennant: bool,
    /// Half size of the body box: x across, y up, z along.
    pub body_half: Vec3,
    /// Centre of the body box relative to the chassis origin.
    pub body_offset: Vec3,
    /// Front pair, rear pair, then the trailing axle's when it is on.
    pub wheels: Vec<WheelSpec>,
    /// The trailing axle is bolted on behind, and the lid runs on over it.
    pub axle: bool,
    /// The lid rack is on: rails round the lid (`kit.rs`).
    pub rails: bool,
    /// Ribbed matting covers the lid (`wear.rs`): loads slide less.
    pub matting: bool,
    /// A drive blower is on the lid (`kit.rs`).
    pub blower: bool,
    /// A line winch is on, on a bumper or the lid.
    pub winch: bool,
    /// The second battery is on the lid (`power.rs`).
    pub pack: bool,
    /// So is a generator (`engine.rs`).
    pub generator: bool,
    /// And a pressure washer (`game/washer.rs`).
    pub washer: bool,
    /// And a tool bin (`game/bin.rs`).
    pub bin: bool,
    /// The main drive has the haul motor (`kit::motors`).
    pub motors: bool,
    /// The rover's own battery is in its niche.
    pub own_pack: bool,
    /// Whether its front and back axles are on. An end without one stands on
    /// blocks, as high as its wheels would hold it.
    pub axles: [bool; 2],
    /// The main drive is on. `layout` says which axle it turns.
    pub motor_on: bool,
    /// A second differential has it turn the other axle as well.
    second: bool,
    /// The differentials can be locked (`kit.rs`).
    pub locks: bool,
    /// A rubber belt goes round the wheels on each side (`belts.rs`).
    pub belts: bool,
    pub gauge: bool,
    pub survey_osd: bool,
    pub pump: bool,
    /// What stands between the battery and the wheels (`gearing.rs`).
    pub gearbox: Gearbox,
    pub controller: Controller,
    /// Where on the lid the crane, winch, blower and pack stand.
    pub layout: crate::kit::Layout,
    /// What feeds what.
    pub loom: Loom,
    /// The lamp bar is on: without it there is nothing to light ahead.
    pub headlamps: bool,
    /// Casing width relative to stock.
    pub tyre_scale: f32,
    pub wheel_radius: f32,
    pub wheel_inertia: f32,
    /// Strut length at full droop, from its top to the hub.
    pub strut: f32,
    pub travel: f32,
    pub spring: f32,
    pub damper: f32,
    /// Torque at standstill, N m: a quarter of the main motor's, and what the
    /// trailing axle's puts into each of its wheels.
    pub stall_torque: f32,
    /// Wheel speed at which a motor has no torque left, rad/s.
    pub free_speed: f32,
    /// How hard the motors hold back with the throttle released, 0..1.
    pub drag_brake: f32,
    pub max_steer: f32,
    pub battery_wh: f32,
    /// Fraction of the body's volume that keeps water out.
    pub sealed: f32,
}

impl RoverSpec {
    pub(crate) const STOCK_KG: f32 = 26.0;

    /// Optical centre of the wide-angle lens on the right cheek, in the
    /// rover's own frame.
    pub fn lens(&self) -> Vec3 {
        let h = self.body_half;
        self.body_offset + Vec3::new(h.x - 0.038, h.y - 0.045, -h.z - 0.063)
    }

    /// The stock machine: a flat cooler let down between the rails of an old
    /// four-wheel logistics frame.
    pub fn cooler() -> RoverSpec {
        Self::shape(Frame::STOCK)
    }

    /// The same, with its frame cut to another size (`frame.rs`).
    pub fn framed(frame: Frame) -> RoverSpec {
        let mut spec = Self::shape(frame);
        if frame != Frame::STOCK {
            spec.weigh();
        }
        spec
    }

    /// One of this size, not yet weighed.
    fn shape(frame: Frame) -> RoverSpec {
        let out = frame.out();
        let wheel = |sx: f32, sz: f32| WheelSpec {
            attach: Vec3::new(sx * (0.25 + out.x), -0.02, sz * (0.22 + out.y)),
            steers: sz < 0.0,
            driven: sz < 0.0,
        };
        RoverSpec {
            frame,
            mass: Self::STOCK_KG,
            // Two fingers forward, over the wheels that pull.
            balance: Vec3::new(0.0, 0.0, -0.035),
            inertia_delta: Vec3::ZERO,
            pennant: true,
            // Low and long: the lid is a hand above the tyres, and what is
            // heavy (batteries, drive, pump) is down between them, so the
            // centre of mass is in the middle of the box, not up in it.
            body_half: frame::STOCK + Vec3::new(out.x, 0.0, out.y),
            body_offset: Vec3::ZERO,
            wheels: vec![
                wheel(-1.0, -1.0),
                wheel(1.0, -1.0),
                wheel(-1.0, 1.0),
                wheel(1.0, 1.0),
            ],
            axle: false,
            rails: true,
            matting: false,
            blower: false,
            winch: false,
            pack: false,
            generator: false,
            washer: false,
            bin: false,
            motors: false,
            own_pack: true,
            axles: [true; 2],
            motor_on: true,
            second: false,
            locks: false,
            belts: false,
            gauge: false,
            survey_osd: false,
            pump: false,
            gearbox: Gearbox::Fixed,
            controller: Controller::Own,
            layout: crate::kit::Layout::default().carried(Frame::STOCK, frame),
            loom: Loom::default(),
            headlamps: true,
            tyre_scale: 1.0,
            wheel_radius: 0.11,
            wheel_inertia: 0.012,
            strut: 0.10,
            travel: 0.08,
            spring: 2100.0,
            damper: 105.0,
            stall_torque: 3.4,
            free_speed: 68.0,
            drag_brake: 0.45,
            max_steer: 0.62,
            battery_wh: power::OWN_WH,
            sealed: 0.22,
        }
    }

    /// How far behind the middle of the body the trailing axle's wheels are,
    /// or would be.
    pub fn trailing(&self) -> f32 {
        crate::kit::axle::Z + self.frame.out().y
    }

    /// How far along the rover it ends, from the middle of the body: the
    /// nose is at negative z, and the trailing axle carries the tail back.
    pub fn end(&self, end: crate::kit::End) -> f32 {
        match end {
            crate::kit::End::Nose => -self.body_half.z,
            crate::kit::End::Tail => self.body_half.z + if self.axle { crate::kit::axle::DECK } else { 0.0 },
        }
    }

    /// The box round the body and whatever deck stands out behind it: its
    /// middle, in the rover's own frame, and half its size.
    pub fn hull(&self) -> (Vec3, Vec3) {
        let (nose, tail) = (self.end(crate::kit::End::Nose), self.end(crate::kit::End::Tail));
        (self.body_offset + Vec3::Z * (nose + tail) * 0.5, Vec3::new(self.body_half.x, self.body_half.y, (tail - nose) * 0.5))
    }

    /// Nothing of it reaches further than this from the chassis origin, but
    /// for the wheels.
    pub fn reach(&self) -> f32 {
        let winch = if self.bumper_winch().is_some() { 0.18 } else { 0.0 };
        self.body_half.length() + self.end(crate::kit::End::Tail) - self.body_half.z + winch
    }

    /// Whether a point in the rover's own frame is on the lid or in the
    /// stack a load makes on it.
    pub fn over_lid(&self, p: Vec3) -> bool {
        let (o, h) = self.hull();
        (p.x - o.x).abs() < h.x + 0.05 && (p.z - o.z).abs() < h.z + 0.05 && p.y > 0.0 && p.y < h.y + 0.5
    }

    /// Allow for the bulge of the loaded sidewall.
    pub fn tyre_half(&self) -> f32 {
        0.041 * self.tyre_scale + 0.009
    }

    pub(crate) fn fit_tyres(&mut self, scale: f32) {
        self.tyre_scale = scale;
        // Only the casing and outer rim change, the motor stays put.
        self.wheel_inertia = 0.012 * (0.25 + (0.30 + 0.45 * scale) * (self.wheel_radius / 0.11).powi(2));
        // The middle axle slides forward on its rails when the trailing
        // tyres need space. Leave a centimetre between the two treads.
        let mut rear = -self.wheels[0].attach.z;
        if self.axle {
            // A steering tyre sweeps its shoulder past the middle pair.
            let sweep = if self.layout.rear_steer { self.wheel_radius.hypot(self.tyre_half()) } else { self.wheel_radius };
            rear = rear.min(self.trailing() - self.wheel_radius - sweep - 0.01);
        }
        for w in &mut self.wheels[2..4] {
            w.attach.z = rear;
        }
        let track = self.body_half.x + self.tyre_half();
        for w in &mut self.wheels {
            w.attach.x = track.copysign(w.attach.x);
        }
    }

    /// Rebuild from the weighed stock machine, so repeated swaps cannot
    /// accumulate errors. Approximate each fitting by a mass at its mount
    /// and keep the same diagonal inertia model as the chassis.
    pub(crate) fn fit_kit(&mut self, kit: &crate::kit::Kit) {
        use crate::kit::Fitting;
        let flags = |s: &Self| (s.layout, s.rails, s.headlamps, s.pennant, s.winch, s.blower, (s.pack, s.generator, s.washer, s.bin), s.axle, s.motors, (s.survey_osd, s.gauge, s.pump, s.locks, s.second, s.own_pack, s.axles, s.motor_on, s.gearbox, s.controller, s.belts));
        let old = flags(self);
        self.layout = kit.layout;
        self.loom = kit.loom;
        self.rails = kit.has(Fitting::Rack);
        self.headlamps = kit.has(Fitting::Lamps);
        self.pennant = kit.has(Fitting::Pennant);
        self.winch = kit.has(Fitting::Winch);
        self.blower = kit.has(Fitting::Blower);
        self.pack = kit.has(Fitting::Pack);
        self.generator = kit.has(Fitting::Generator);
        self.washer = kit.has(Fitting::Washer);
        self.bin = kit.has(Fitting::Bin);
        self.motors = kit.has(Fitting::Motors);
        self.belts = kit.has(Fitting::Tracks);
        self.pump = kit.has(Fitting::Pump);
        self.gauge = kit.has(Fitting::Gauge);
        self.survey_osd = kit.has(Fitting::SurveyOsd);
        self.locks = kit.has(Fitting::Locks);
        self.couple(kit.has(Fitting::Drive), kit.has(Fitting::Rear));
        self.axles = [kit.has(Fitting::Front), kit.has(Fitting::Back)];
        self.gearbox = Gearbox::of(kit.tag(Fitting::Gearbox));
        self.controller = Controller::of(kit.tag(Fitting::Controller));
        self.own_pack = kit.has(Fitting::Battery);
        self.battery_wh = self.packs().iter().sum();
        let had_axle = self.axle;
        self.axle = kit.has(Fitting::Axle);
        self.wheels.truncate(4);
        if self.axle {
            self.wheels.extend(crate::kit::axle::wheels(self.trailing(), self.layout.rear_steer));
        }
        if self.axle || had_axle {
            self.fit_tyres(self.tyre_scale);
        }
        if old != flags(self) {
            self.weigh();
        }
    }

    fn weigh(&mut self) {
        use crate::cargo::ItemKind;
        use crate::kit::Fitting;
        let stock = Self::cooler();
        let mut plain = Self::shape(self.frame);
        plain.layout.drive = self.layout.drive;
        // The steel let into the frame lies evenly about the middle.
        let mut mass = stock.mass + self.frame.steel();
        let axes = |v: Vec3| Vec3::splat(v.length_squared()) - v * v;
        let mut moment = stock.balance * stock.mass;
        let mut inertia = axes(stock.balance) * stock.mass;
        for (kind, was, now) in [
            (ItemKind::Crane, stock.layout.crane.is_some(), self.layout.crane.is_some()),
            (ItemKind::LidRack, stock.rails, self.rails),
            (ItemKind::LampBar, stock.headlamps, self.headlamps),
            (ItemKind::Pennant, stock.pennant, self.pennant),
            (ItemKind::Winch, stock.winch, self.winch),
            (ItemKind::Blower, stock.blower, self.blower),
            (ItemKind::SparePack, stock.pack, self.pack),
            (ItemKind::Generator, stock.generator, self.generator),
            (ItemKind::Washer, stock.washer, self.washer),
            (ItemKind::ToolBin, stock.bin, self.bin),
            (ItemKind::Axle, stock.axle, self.axle),
            (ItemKind::HaulMotors, stock.motors, self.motors),
            (ItemKind::RearDrive, stock.second, self.second),
            (ItemKind::FrontAxle, stock.axles[0], self.axles[0]),
            (ItemKind::BackAxle, stock.axles[1], self.axles[1]),
            (ItemKind::MainDrive, stock.motor_on, self.motor_on),
            (ItemKind::MainPack, stock.own_pack, self.own_pack),
            (ItemKind::TyrePump, stock.pump, self.pump),
            (ItemKind::AirGauge, stock.gauge, self.gauge),
            (ItemKind::SurveyOsd, stock.survey_osd, self.survey_osd),
            (ItemKind::DiffLocks, stock.locks, self.locks),
            (ItemKind::Tracks, stock.belts, self.belts),
            (ItemKind::ManualBox, false, self.gearbox == Gearbox::Manual),
            (ItemKind::AutoBox, false, self.gearbox == Gearbox::Auto),
            (ItemKind::FieldControl, false, self.controller == Controller::Field),
            (ItemKind::RaceControl, false, self.controller == Controller::Race),
        ] {
            let fitting = Fitting::of(kind).unwrap();
            let kg = kind.build().1;
            let before = fitting.room(&stock).0;
            // What it runs on is weighed where a standard rover has it, so
            // the ride height and wheelbase are left out of the balance.
            let after = fitting.room(if fitting == Fitting::Tracks || crate::kit::BASICS.contains(&fitting) { &plain } else { self }).0;
            let from = if was { kg } else { 0.0 };
            let to = if now { kg } else { 0.0 };
            mass += to - from;
            moment += after * to - before * from;
            inertia += axes(after) * to - axes(before) * from;
        }
        self.mass = mass;
        self.balance = moment / mass;
        self.inertia_delta = inertia - axes(self.balance) * mass;
        if self.frame != Frame::STOCK {
            self.inertia_delta += Self::spread(frame::HULL_KG + self.frame.steel(), self.body_half) - Self::spread(frame::HULL_KG, stock.body_half);
        }
    }

    pub fn inertia(&self) -> Vec3 {
        Self::spread(Self::STOCK_KG, frame::STOCK) + self.inertia_delta
    }

    /// The inertia of so much machine in a body this size.
    fn spread(kg: f32, half: Vec3) -> Vec3 {
        // A flat box with its weight out at the edges: the batteries hang
        // on the flanks and the wheels stand outside them.
        let (w, h, l) = (half.x * 2.75, half.y * 2.0, half.z * 2.3);
        let k = kg / 12.0;
        Vec3::new(k * (h * h + l * l), k * (w * w + l * l), k * (w * w + h * h))
    }

    /// One pair of shafts on its own is good for less than the motor has:
    /// this much each, of what a wheel gets with all four at work.
    const ONE_PAIR: f32 = 1.7;

    /// Which speed controller actually drives the motor. The fitted ESC
    /// stays on the chassis (including its mass) even when bypassed.
    pub fn drive_controller(&self) -> Option<Controller> {
        if !self.motor_on { return None; }
        self.loom.motor.controller(self.controller)
    }

    /// Whether the main drive turns all four wheels and not only one pair.
    pub fn all_driven(&self) -> bool {
        self.motor_on && self.second
    }

    /// Whether it has its wheels under it and is not up on blocks.
    pub fn rolls(&self) -> bool {
        self.axles == [true; 2]
    }

    /// How far along the rover the axle at this end is.
    pub fn pair(&self, end: crate::kit::End) -> f32 {
        self.wheels[if end == crate::kit::End::Nose { 0 } else { 2 }].attach.z
    }

    /// What its own battery and the second pack give the drive to work with,
    /// or nothing for one that is off or wired apart, Wh.
    pub(crate) fn packs(&self) -> [f32; 2] {
        let joined = self.pack && self.loom.joined();
        [if self.own_pack { power::OWN_WH } else { 0.0 }, if joined { power::PACK_WH } else { 0.0 }]
    }

    fn both_packs(&self) -> bool {
        self.own_pack && self.pack && self.loom.joined()
    }

    /// The second pack is on, and a supply of its own.
    pub fn pack_apart(&self) -> bool {
        self.pack && !self.loom.joined()
    }

    /// Say which wheels the main drive turns, if it is on: the pair `layout`
    /// has it bolted to, or with a second differential all four.
    pub(crate) fn couple(&mut self, motor: bool, second: bool) {
        (self.motor_on, self.second) = (motor, second);
        let front = self.layout.drive == crate::kit::End::Nose;
        for (i, w) in self.wheels.iter_mut().take(4).enumerate() {
            w.driven = motor && (second || (i < 2) == front);
        }
    }

    /// The torque a wheel is given at standstill, N m. The main motor's is
    /// shared out over however many wheels it turns.
    pub fn pull(&self, wheel: usize) -> f32 {
        if !self.wheels[wheel].driven {
            return 0.0;
        }
        if wheel >= 4 {
            return self.stall_torque;
        }
        self.motor() * self.reduction() * if self.second { 1.0 } else { Self::ONE_PAIR }
    }

    /// What the main motor has for each wheel with all four at work, N m.
    fn motor(&self) -> f32 {
        self.stall_torque * if self.motors { crate::kit::motors::PULL } else { 1.0 }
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
    /// The clutch on this pair has engaged.
    #[serde(skip)]
    pub locked: bool,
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
const BENDS: f32 = 6.0;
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
            locked: false,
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
/// Two wheels turning more differently than this will not lock together: the
/// clutch waits for the spinning one to slow, rad/s.
const BITES: f32 = 14.0;

/// One air circuit feeds all the tyres. The valve can reverse mid-cycle.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Tyres {
    kpa: f32,
    pub soft: bool,
}

impl Default for Tyres {
    fn default() -> Self {
        Self { kpa: Self::ROAD, soft: false }
    }
}

impl Tyres {
    const ROAD: f32 = 90.0;
    const SOFT: f32 = 30.0;

    pub fn toggle(&mut self) {
        self.soft = !self.soft;
    }

    /// The workshop hose has its own compressor and gauge.
    pub fn service(&mut self, soft: bool) -> bool {
        let before = (self.soft, self.kpa);
        self.soft = soft;
        self.kpa = self.target();
        before != (self.soft, self.kpa)
    }

    pub fn pressure(self) -> f32 {
        self.kpa
    }

    pub fn target(self) -> f32 {
        if self.soft { Self::SOFT } else { Self::ROAD }
    }

    /// Return compressor draw in watts. Venting needs no compressor.
    fn step(&mut self, dt: f32, fed: f32) -> f32 {
        if self.soft {
            self.kpa = (self.kpa - 20.0 * dt).max(Self::SOFT);
        } else if fed > 0.0 && self.kpa < Self::ROAD {
            // Short of power, it is slower.
            self.kpa = (self.kpa + 10.0 * dt * fed).min(Self::ROAD);
            return 65.0 * fed.max(1.0);
        }
        0.0
    }

    // A wider footprint floats on loose soil. On hard ground the extra
    // sidewall flex just costs energy. Water drag is independent of flotation.
    // A belt has the same footprint whatever is in the tyres under it.
    fn contact(self, width: f32, belted: bool, surface: Surface, wet: f32, worn: f32) -> (f32, f32, f32) {
        let low = (Self::ROAD - self.kpa) / (Self::ROAD - Self::SOFT);
        // Width spreads the load even at road pressure. Once aired down
        // there is less sink left to recover with a broader tread.
        let footprint = low + (width - 1.0) * (0.95 - 0.35 * low);
        let loose = match surface {
            Surface::Mud | Surface::Sand | Surface::Snow => footprint,
            Surface::Grass | Surface::Dirt | Surface::Gravel => footprint * 0.45,
            _ => 0.0,
        };
        let ((loose, ribs), low, width) = if belted { (crate::belts::footprint(surface), 0.0, 1.0) } else { ((loose, 1.0), low, width) };
        let (slick, heavy) = surface.wet();
        let (firmer, heavier) = surface.worn(worn, wet);
        let lift = surface.sink() * 0.55 * loose;
        let grip = ribs * firmer * surface.grip() * (1.0 + 0.35 * loose) * (1.0 - slick * wet);
        let rolling = heavier * surface.rolling() * (1.0 - 0.5 * loose) * (1.0 + heavy * wet) + 0.016 * low + 0.016 * (width - 1.0);
        (lift, grip, rolling)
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

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum DriveMode {
    #[default]
    Normal,
    Crawl,
    Boost,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Drive {
    pub mode: DriveMode,
    // Shared drive electronics, degrees above a nominal 20 C.
    rise: f32,
    // How fast the blower is turning, 0 stopped .. 1 flat out (`kit.rs`).
    #[serde(default)]
    fan: f32,
    // Keep the converter off through cooldown, even across mode changes.
    #[serde(default)]
    tripped: bool,
    // A tool's setting, never saved: how much stronger than their own the
    // motors are, so 0 is as they come.
    #[serde(skip)]
    stronger: f32,
}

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

    pub fn cycle(&mut self) {
        self.mode = match self.mode {
            DriveMode::Crawl => DriveMode::Normal,
            DriveMode::Normal => DriveMode::Boost,
            DriveMode::Boost => DriveMode::Crawl,
        };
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

    /// `bulk` is what it takes to warm the controller, J per degree.
    fn exchange_heat(&mut self, losses: f32, bulk: f32, shed: f32, dt: f32) {
        self.rise += dt * (losses / bulk - self.rise * shed);
        self.tripped = self.limited();
    }

    pub fn limited(self) -> bool {
        self.temperature() >= if self.tripped { Self::RESET } else { Self::TRIP }
    }

    /// How fast the blower is turning, 0 stopped .. 1 flat out.
    pub fn fan(self) -> f32 {
        self.fan
    }

    /// The blower's thermostat: it cuts in hot, turns faster the hotter it
    /// reads the drive to be and runs on until that has cooled. It knows only
    /// what is on its lead (`sense.rs`), and with nothing there stays still.
    /// Wired to a switch it is flat out or still, as that stands. Returns its
    /// draw, W.
    fn blow(&mut self, able: bool, switch: Option<bool>, felt: Option<f32>, fed: f32, dt: f32) -> f32 {
        use crate::kit::blower::{DRAW_W, OFF, ON};
        let t = felt.unwrap_or(f32::MIN);
        let want = able && switch.unwrap_or(t > ON || (self.fan > 0.2 && t > OFF));
        let hot = if switch.is_some() { 1.0 } else { ((t - ON) / 30.0).clamp(0.0, 1.0) };
        let pace = if want { fed * (0.45 + 0.55 * hot) } else { 0.0 };
        self.fan += (pace - self.fan).clamp(-0.45 * dt, 1.6 * dt);
        DRAW_W * self.fan
    }

    fn cutback(self) -> f32 {
        ((self.temperature() - Self::TRIP) / 20.0).clamp(0.0, 1.0)
    }

    fn boosting(self) -> bool {
        self.mode == DriveMode::Boost && !self.limited()
    }

    fn torque(self, throttle: f32, relative_speed: f32, boost: f32) -> f32 {
        // Crawl regulates wheel speed in either direction. Keep braking
        // available during thermal cutback and when switching at speed.
        let demand = match self.mode {
            DriveMode::Normal | DriveMode::Boost => throttle - relative_speed,
            DriveMode::Crawl => (throttle - 13.0 * relative_speed).clamp(-0.65, 0.65),
        };
        let peak = if self.mode == DriveMode::Boost { boost } else { 1.0 };
        if demand * relative_speed < 0.0 {
            return (peak * demand).clamp(-1.0, 1.0);
        }
        let peak = if self.boosting() { peak } else { 1.0 };
        let limit = peak + (0.35 - peak) * self.cutback();
        (peak * demand).clamp(-limit, limit)
    }
}

#[derive(Clone, Debug)]
pub struct Rover {
    pub drive: Drive,
    /// Where the gearbox stands, if there is one.
    pub gears: Gears,
    braking: bool,
    /// On belts, the driver is backing up (`belts.rs`).
    pub(crate) astern: bool,
    pub tyres: Tyres,
    pub glass: crate::glass::Glass,
    pub(crate) head_override: Option<bool>,
    /// What the driver has told the blower. `None` leaves it to the heat.
    pub(crate) blower_switch: Option<bool>,
    /// The same for the differential locks. Left alone, they go in with crawl.
    pub(crate) lock_switch: Option<bool>,
    /// The lamps wait to be thrown, however dark it gets.
    pub(crate) no_dusk: bool,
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
    /// What is in the second pack while it is wired apart, Wh. This is only
    /// for the step: `Kit::pack_wh` keeps it.
    pub(crate) apart_wh: f32,
    apart_error_wh: f32,
    /// And what that stands at, V.
    pub apart_volts: f32,
    /// How long the converter's breaker is out for yet, and how long too much
    /// has been asked of it, s.
    breaker: f32,
    over: f32,
    /// What is being asked of the converter, W.
    pub converter_w: f32,
    /// How much of the camera's picture is lost to motor noise, 0..1.
    pub hum: f32,
    /// Electrical power being drawn from the main battery right now, W.
    pub power_w: f32,
    /// How much of that is not the rover's own doing (`also_draw`), W.
    also_w: f32,
    /// What the batteries stand at under the load, V (`power.rs`).
    pub volts: f32,
    /// How well the converter feeds what is on it, 0..1. For any one part ask
    /// `fed`: it may be wired to something else.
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
    /// The generator, if there is one on.
    pub engine: Engine,
    /// What the washer's pump is drawing, W (`game/washer.rs`).
    pub washing: f32,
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
    gears: Gears,
    #[serde(default)]
    engine: Engine,
    #[serde(default)]
    pub tyres: Tyres,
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
    also_w: f32,
    volts: f32,
    rail: f32,
    #[serde(default)]
    apart_volts: f32,
    #[serde(default)]
    breaker: f32,
    #[serde(default)]
    over: f32,
    #[serde(default)]
    hum: f32,
    // Forces applied after the chassis stepped, e.g. a resident lifting it.
    push: Vec3,
    twist: Vec3,
}

impl Rover {
    pub fn locked(&self) -> bool {
        self.wheels.iter().any(|w| w.locked)
    }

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
            gears: Gears::default(),
            tyres: Tyres::default(),
            glass: Default::default(),
            head_override: None,
            blower_switch: None,
            lock_switch: None,
            no_dusk: false,
            battery_wh: spec.battery_wh,
            pos,
            rot,
            vel: Vec3::ZERO,
            ang: Vec3::ZERO,
            wheels: vec![Wheel::default(); spec.wheels.len()],
            braking: false,
            astern: false,
            throttle: 0.0,
            steer: 0.0,
            energy_error_wh: 0.0,
            power_w: 0.0,
            washing: 0.0,
            also_w: 0.0,
            volts: power::rested(1.0),
            rail: 1.0,
            apart_wh: 0.0,
            apart_error_wh: 0.0,
            apart_volts: power::rested(1.0),
            breaker: 0.0,
            over: 0.0,
            converter_w: 0.0,
            hum: 0.0,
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
            engine: Engine::default(),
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
        if self.spec.battery_wh > 0.0 { (self.battery_wh / self.spec.battery_wh).clamp(0.0, 1.0) } else { 0.0 }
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

    /// Be the machine this kit makes of it, with a wheel for every hub.
    pub(crate) fn fit_kit(&mut self, kit: &crate::kit::Kit) {
        self.spec.fit_kit(kit);
        self.wheels.resize(self.spec.wheels.len(), Wheel::default());
    }

    pub fn save(&self) -> RoverSave {
        RoverSave {
            pos: self.pos.to_array(),
            rot: self.rot.to_array(),
            vel: self.vel.to_array(),
            ang: self.ang.to_array(),
            drive: self.drive,
            gears: self.gears,
            engine: self.engine,
            tyres: self.tyres,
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
                also_w: self.also_w,
                volts: self.volts,
                rail: self.rail,
                apart_volts: self.apart_volts,
                breaker: self.breaker,
                over: self.over,
                hum: self.hum,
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
        self.gears = s.gears;
        self.engine = s.engine;
        self.tyres = s.tyres;
        self.glass = s.glass.clone();
        self.head_override = s.head_override;
        self.tyres.kpa = self.tyres.kpa.clamp(Tyres::SOFT, Tyres::ROAD);
        self.battery_wh = s.battery_wh;
        self.odometer = s.odometer;
        self.flooded = s.flooded;
        self.draining = false;
        // A save from before the drive could dry out was simply drowned.
        self.damp = if s.flooded { s.damp.max(Rover::WAKES + 0.01) } else { s.damp.clamp(0.0, Rover::WAKES) };
        // Whatever is bolted on is settled after this (`fit_kit`).
        self.wheels = s.motion.wheels.clone();
        if self.wheels.len() < self.spec.wheels.len() {
            self.wheels.resize(self.spec.wheels.len(), Wheel::default());
        }
        self.throttle = s.motion.throttle;
        self.steer = s.motion.steer;
        self.braking = s.motion.braking;
        self.cough = s.motion.cough;
        self.energy_error_wh = s.motion.energy_error_wh;
        self.also_w = s.motion.also_w;
        // A save from before the voltage could fall has none.
        (self.volts, self.rail) = if s.motion.volts > 0.0 { (s.motion.volts, s.motion.rail) } else { (power::rested(self.charge()), 1.0) };
        self.apart_volts = if s.motion.apart_volts > 0.0 { s.motion.apart_volts } else { power::rested(1.0) };
        (self.breaker, self.over, self.hum) = (s.motion.breaker, s.motion.over, s.motion.hum);
        self.push = s.motion.push;
        self.twist = s.motion.twist;
    }

    pub fn brake_lights(&self) -> bool {
        self.braking && self.lit()
    }

    /// The winch, which works outside the rover's own step, takes this much
    /// as well, W. The battery behind it answers for that in the next step.
    pub fn also_draw(&mut self, watts: f32) {
        self.also_w = watts;
    }

    /// Which battery is behind a part, if its wire leads to one.
    pub fn bus(&self, wire: Wire) -> Option<Bus> {
        self.spec.loom.bus(wire, self.spec.pack)
    }

    fn bus_volts(&self, bus: Bus) -> f32 {
        if bus == Bus::Main { self.volts } else { self.apart_volts }
    }

    /// Whether there is anything left in the battery behind a part. A
    /// breaker that is out goes back in, so that does not count.
    pub fn powered(&self, wire: Wire) -> bool {
        match self.bus(wire) {
            Some(Bus::Main) => self.battery_wh > 0.0,
            Some(Bus::Apart) => self.apart_wh > 0.0,
            None => false,
        }
    }

    /// The converter's breaker is out, and all that hangs on it is dead.
    pub fn tripped(&self) -> bool {
        self.breaker > 0.0
    }

    /// How well a part is fed: 0 not at all, 1 as it was made to be. Straight
    /// off a full battery it gets rather more than that.
    pub fn fed(&self, wire: Wire) -> f32 {
        let Some(bus) = self.bus(wire).filter(|_| self.powered(wire)) else { return 0.0 };
        if !self.spec.loom.converted(wire) {
            power::raw(self.bus_volts(bus))
        } else if self.tripped() {
            0.0
        } else {
            self.rail
        }
    }

    /// The share of its strength a motor on this wire has.
    pub fn vigour(&self, wire: Wire) -> f32 {
        match self.bus(wire) {
            Some(bus) if !self.spec.loom.converted(wire) => power::vigour(self.bus_volts(bus)),
            _ => self.fed(wire),
        }
    }

    /// Its lamps, front and back, would burn if they were switched on.
    fn lit(&self) -> bool {
        !self.flooded && !self.coughing && self.fed(Wire::Lamps) > 0.0
    }

    /// How brightly its lamps burn at this many seconds, 1 as they should.
    /// Short of power they go dim and unsteady, and off a full battery with
    /// no converter between they burn over bright.
    pub fn lamplight(&self, t: f32) -> f32 {
        let fed = self.fed(Wire::Lamps);
        let short = (1.0 - fed).max(0.0);
        fed.max(fed * fed) * (1.0 - 0.35 * short * (0.5 + 0.5 * (t * 11.0).sin() * (t * 4.3).sin()))
    }

    /// The most it can draw before the motors go weak, W.
    pub fn budget(&self) -> f32 {
        power::budget(self.charge(), self.spec.both_packs())
    }

    /// The tyre pump is running: it has air to put in and power to do it with.
    pub fn pumping(&self) -> bool {
        self.spec.pump && !self.flooded && self.fed(Wire::Pump) > 0.0 && self.tyres.kpa < self.tyres.target()
    }

    /// The dusk relay, unless it is off, says it is dark.
    pub fn dusk(&self, sun: f32) -> bool {
        !self.no_dusk && sun < DUSK
    }

    /// Dusk switch and reverse contact.Opposite throttle first brakes
    /// the rover. Keep the reversing light on while coasting backwards.
    pub fn lamps(&self, sun: f32) -> (bool, bool) {
        let live = self.lit();
        let speed = self.speed();
        let reverse = speed < -0.2 || (speed < 0.2 && self.throttle < -0.05);
        (live && self.spec.headlamps && self.head_override.unwrap_or(self.dusk(sun)), live && reverse)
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
        let gyro = self.ang.cross(world_inertia * self.ang);
        self.ang += world_inertia.inverse() * (torque - gyro) * dt;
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
        // Up on blocks it stays where it is.
        let blocked = Controls { handbrake: true, throttle: 0.0, steer: 0.0, ..*input };
        let input = if spec.rolls() { input } else { &blocked };
        let up = self.up();
        let fwd = self.forward();
        let speed = self.vel.dot(fwd);

        // The driver's hands: quick, but not instant.
        let controller = spec.drive_controller();
        let want = if controller.is_some() { input.throttle.clamp(-1.0, 1.0) } else { 0.0 };
        let manner = controller.unwrap_or_default().manner();
        // Letting go is always quick.
        let follows = if want.abs() < self.throttle.abs() || want * self.throttle < 0.0 { manner.follows.max(7.0) } else { manner.follows };
        self.throttle += (want - self.throttle).clamp(-follows * dt, follows * dt);
        // Less lock at speed, so a keyboard tap is not a spin.
        let lock = spec.max_steer / (1.0 + (speed / 3.5).powi(2));
        let want = input.steer.clamp(-1.0, 1.0) * lock;
        self.steer += (want - self.steer).clamp(-3.0 * dt, 3.0 * dt);

        let live = !self.flooded;
        // A drive that has had water in it comes back weak and misses
        // beats, fewer and shorter as the last of the damp leaves it.
        let wetness = (self.damp / Rover::WAKES).min(1.0);
        self.cough = if self.damp > 0.0 { self.cough + dt } else { 0.0 };
        let beat = (self.cough * 7.3).sin() * (self.cough * 2.9).sin() + 0.35 * (self.cough * 17.0).sin();
        self.coughing = live && self.damp > 0.0 && beat > 1.05 - 0.8 * wetness;
        // A flat battery still crawls home.
        let power = if controller.is_none() || !live || self.coughing || spec.battery_wh <= 0.0 {
            0.0
        } else if self.battery_wh <= 0.0 {
            0.12
        } else {
            (1.0 - 0.4 * wetness) * power::vigour(self.volts)
        };
        // Crawl holds a wheel speed well inside what any voltage can do.
        let free_speed = spec.free_speed * if self.drive.mode == DriveMode::Crawl { 1.0 } else { power::pace(self.volts) * manner.revs } / spec.reduction();
        // Parked: the motors hold the wheels.
        let slow = speed.abs() < 0.35;
        // Belts can turn it where it stands.
        let belted = spec.belted();
        let pivoting = belted && input.steer.abs() > 0.05 && !input.handbrake && power > 0.0;
        let parked = slow && !pivoting && (input.handbrake || (self.hauling.is_none() && self.throttle.abs() < 0.03 && input.throttle == 0.0));

        let gravity = Vec3::NEG_Y * (spec.mass * GRAVITY);
        let mut force = gravity + self.push;
        let mut torque = self.twist;
        self.push = Vec3::ZERO;
        self.twist = Vec3::ZERO;
        let mut losses = 0.0;
        // Fixed air flow through one valve and pump for the whole set.
        let volume = spec.tyre_scale * spec.wheels.len() as f32 / 4.0;
        // What each part on the loom draws, W, and how well it is fed.
        let mut draws = [0.0; Wire::ALL.len()];
        let fed = |rover: &Self, wire| if live { rover.fed(wire) } else { 0.0 };
        draws[Wire::Winch as usize] = std::mem::take(&mut self.also_w);
        draws[Wire::Washer as usize] = self.washing;
        if !self.coughing && fed(self, Wire::Camera) > 0.0 {
            draws[Wire::Camera as usize] = 9.0;
        }
        if spec.pump {
            let fed = fed(self, Wire::Pump);
            draws[Wire::Pump as usize] = self.tyres.step(dt / volume, fed);
        }
        let mut power_w = 0.0;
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

        // Aim both racks around the fixed middle pair. A shorter wheelbase
        // asks more of the tail rack. Ease it back towards centre at speed.
        let rear_lock = if spec.axle && spec.layout.rear_steer {
            let middle = spec.wheels[2].attach.z;
            let ratio = (spec.trailing() - middle) / (middle - spec.wheels[0].attach.z);
            -(self.steer.tan() * ratio).atan().clamp(-0.48, 0.48) / (1.0 + (speed / 2.5).powi(2))
        } else {
            0.0
        };
        // Through open differentials a motor turns at the average of its wheels.
        let turning = |from: usize, to: usize| {
            let (sum, n) = (from..to).filter(|&i| spec.wheels[i].driven).fold((0.0, 0.0), |(sum, n), i| (sum + self.wheels[i].spin, n + 1.0f32));
            sum / n.max(1.0)
        };
        let shafts = [turning(0, 4), turning(4, spec.wheels.len())];
        let crawling = self.drive.mode == DriveMode::Crawl;
        let ratio = self.gears.step(spec.gearbox, shafts[0] / free_speed, speed / (spec.wheel_radius * free_speed), self.throttle, crawling, dt);
        // What reaches the wheels of the motor's own torque.
        let through = if self.gears.changing() { 0.0 } else { ratio * spec.gearbox.keeps() };
        for (i, ws) in spec.wheels.iter().copied().enumerate().filter(|_| !still) {
            let mut w = self.wheels[i];
            w.steer = w.bent + if !ws.steers || (belted && i < 4) { 0.0 } else if i >= 4 { rear_lock } else { self.steer };
            let top = self.pos + self.rot * ws.attach;
            // Find where the strut's line meets firm ground.
            let gap = |t: f32| {
                let p = top - up * t;
                let (firm, surface, worn) = world.footing(p.x, p.z);
                let (lift, _, _) = self.tyres.contact(spec.tyre_scale, belted && i < 4, surface, air.wet, worn);
                (p.y - firm - lift, p)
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
                // Crawl holds the trailing axle's own motor to the same pace.
                let (geared, through) = if i < 4 { (ratio, through) } else { (if crawling { ratio } else { 1.0 }, 1.0) };
                let shaft = shafts[usize::from(i >= 4)] / free_speed * geared;
                let turn = self.drive.torque(self.throttle, shaft, manner.boost);
                if turn * shaft >= 0.0 {
                    spec.pull(i) * turn * through * strength
                } else if spec.gearbox != Gearbox::Fixed && !crawling && self.throttle * shaft > 0.0 {
                    // Turned faster than it can go in this gear, the motor
                    // holds back. The trailing axle's freewheels.
                    if i < 4 { spec.pull(i) * turn * through * strength } else { 0.0 }
                } else {
                    // Against the way it is going: the brakes, on every wheel.
                    // A stronger motor comes with brakes to match.
                    braked = true;
                    let rel = w.spin / free_speed * if crawling { ratio } else { 1.0 };
                    let hold = self.drive.torque(self.throttle, rel, manner.boost);
                    if hold * rel < 0.0 { spec.motor() * hold * strength } else { 0.0 }
                }
            } else {
                -spec.drag_brake * spec.stall_torque * (w.spin / 5.0).clamp(-1.0, 1.0)
            };
            // The handbrake works the rear wheels: locking the fronts at
            // speed would put a loaded rover on its nose.
            // Hauled on the arm with no throttle, a wheel is a ratchet.
            let ratchet = self.hauling.is_some_and(|way| slow && input.throttle == 0.0 && w.spin * way < -0.2);
            let mut resist: f32 = if parked || ratchet || (input.handbrake && (ws.attach.z > 0.0 || !spec.rolls())) { 14.0 } else { 0.0 };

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
                let (_, grip, rolling) = self.tyres.contact(spec.tyre_scale, belted && i < 4, surface, air.wet, if on.is_some() { 0.0 } else { ground.worn });
                let (firm, heavy) = if on.is_some() { (1.0, 1.0) } else { ground.footing() };
                let (grip, rolling) = (grip * firm, rolling * heavy);
                let limit = grip * load;
                // Braking unloads the trailing axle. If it locks, even a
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
            // The main motor makes the same heat however many wheels share its work.
            // Brakes make theirs out at the wheels.
            if ws.driven && !braked && (!parked || self.throttle.abs() > 0.02) && spec.stall_torque > 0.0 {
                let share = if i < 4 && !spec.all_driven() { 0.5 } else { 1.0 };
                let current = drive / (spec.stall_torque * strength) / if i < 4 { ratio * spec.gearbox.keeps() * spec.reduction() } else { 1.0 };
                losses += 42.0 * share * current.powi(2) * manner.losses;
            }
            let shaft_w = if ws.driven { drive * w.spin } else { 0.0 };
            if shaft_w > 0.0 {
                let motor_w = shaft_w / 0.8 / if i < 4 { spec.gearbox.keeps() } else { 1.0 };
                // More hub speed needs more voltage. Ramp the converter
                // up to half free speed, losing up to 18 W per 100 W
                // delivered. Near stall, current losses dominate instead.
                let duty = (w.spin.abs() * if i < 4 { ratio } else { 1.0 } / (0.5 * spec.free_speed)).min(1.0);
                if self.drive.boosting() {
                    losses += motor_w * 0.18 * duty * manner.losses;
                }
                power_w += motor_w;
            } else {
                power_w += shaft_w * 0.3;
            }
            w.spin += (drive + ground_torque) / spec.wheel_inertia * dt;
            let slow = resist / spec.wheel_inertia * dt;
            w.spin = if w.spin.abs() <= slow { 0.0 } else { w.spin - slow * w.spin.signum() };
            w.locked = false;
            self.wheels[i] = w;
        }

        // What the shafts carry from one wheel to another.
        if spec.all_driven() {
            let ahead = (self.wheels[0].spin + self.wheels[1].spin - self.wheels[2].spin - self.wheels[3].spin) * 0.5;
            let step = (COUPLING * ahead).clamp(-COUPLED, COUPLED) * 0.5 / spec.wheel_inertia * dt;
            for (i, w) in self.wheels[..4].iter_mut().enumerate() {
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
        // The gear between the belts does what the locks would.
        if spec.locks && !belted && live && self.battery_wh > 0.0 && self.lock_switch.unwrap_or(self.drive.mode == DriveMode::Crawl) {
            for (pair, ws) in self.wheels.chunks_exact_mut(2).zip(spec.wheels.chunks_exact(2)) {
                if ws[0].driven && (pair[0].spin - pair[1].spin).abs() < BITES {
                    let both = (pair[0].spin + pair[1].spin) * 0.5;
                    for wheel in pair {
                        wheel.spin = both;
                        wheel.locked = true;
                    }
                }
            }
        }

        if belted && !still {
            let hold = pivoting && slow && self.throttle.abs() < 0.03;
            power_w += self.run_belts(power, hold, dt);
            // What comes up between the wheels meets the belt.
            for (side, along) in [0, 1].into_iter().flat_map(|s| crate::belts::ROLLERS.map(|a| (s, a))) {
                let p = self.pos + self.rot * self.roller(side, along);
                let ground = world.ground(p.x, p.z);
                let (lift, grip, _) = self.tyres.contact(1.0, true, ground.surface, air.wet, ground.worn);
                let (mut depth, mut n) = (ground.hard + lift - p.y, world.normal(p.x, p.z));
                for ob in &near {
                    let (gap, way) = outside(ob, p);
                    if -gap > depth.max(0.0) && way.dot(up) > CLIMBABLE {
                        (depth, n) = (-gap, way);
                    }
                }
                if depth <= 0.0 {
                    continue;
                }
                let r = p - self.pos;
                let v = self.vel + self.ang.cross(r);
                let load = (crate::belts::ROLLER_K * depth - crate::belts::ROLLER_D * v.dot(n)).clamp(0.0, spec.mass * GRAVITY * 4.0);
                let ahead = (fwd - n * fwd.dot(n)).normalize_or_zero();
                let slide = v - n * v.dot(n) - ahead * (self.wheels[side].spin * spec.wheel_radius);
                let rub = -slide * crate::belts::rub(parked).min(grip * load / slide.length().max(1e-4));
                let push = n * load + rub;
                force += push;
                torque += r.cross(push);
                // Its two wheels stand on whatever the belt does.
                for w in [side, side + 2] {
                    self.wheels[w].load += load * 0.5;
                    self.wheels[w].grounded = true;
                }
                if !parked {
                    let back = rub.dot(ahead) * spec.wheel_radius * 0.5 / spec.wheel_inertia * dt;
                    self.wheels[side].spin -= back;
                    self.wheels[side + 2].spin -= back;
                }
            }
        }

        for w in &mut self.wheels {
            w.angle = (w.angle + w.spin * dt) % std::f32::consts::TAU;
        }
        power_w += losses;
        let blown_by = fed(self, Wire::Blower);
        let felt = self.reads(crate::sense::Input::Thermostat);
        draws[Wire::Blower as usize] = self.drive.blow(spec.blower && blown_by > 0.0, self.blower_switch, felt, blown_by, dt);
        let blown = crate::kit::blower::COOLING * crate::kit::blower::reaches(spec.layout.blower.z as f32 * crate::kit::HOLE - spec.frame.out().y);
        let shed = 0.032 + 0.008 * speed.abs() + blown * self.drive.fan;
        self.drive.exchange_heat(losses, manner.bulk, shed, dt);
        // The wiper is part of the camera.
        let wiper = fed(self, Wire::Camera) > 0.0;
        draws[Wire::Camera as usize] += self.glass.step(&self.wheels, wiper, dt, air.rain, speed.max(0.0));
        // Sense retarding torque at grounded hubs, including lift-off braking.
        // Two thresholds (m/s² equivalent) keep chatter out of the lamps.
        let retardation = -hub_torque * speed.signum() / (spec.wheel_radius * spec.mass);
        let threshold = if self.braking { 0.4 } else { 0.9 };
        self.braking = speed.abs() > 0.2 && (input.handbrake || retardation > threshold);

        // The body itself: corners and belly against ground, water and walls.
        let h = spec.body_half;
        let o = spec.body_offset;
        let volume = h.x * h.y * h.z * 8.0;
        // The top of the tail is the end of the deck, when there is one.
        let tail = spec.end(crate::kit::End::Tail);
        let mut points = [(Vec3::ZERO, 0.0f32); 22];
        let mut k = 0;
        for sx in [-1.0, 1.0] {
            for sy in [-1.0, 1.0] {
                for sz in [-1.0, 1.0] {
                    let z = if sy > 0.0 && sz > 0.0 { tail } else { sz * h.z };
                    points[k] = (o + Vec3::new(sx * h.x, sy * h.y, z), 0.0);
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
        let mut count = 10 + spec.wheels.len();
        // A winch on a bumper is the first thing into a bank or a wall.
        if let Some(end) = spec.bumper_winch() {
            let (c, half) = crate::kit::Fitting::Winch.room(&spec);
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                points[count] = (c + half * Vec3::new(sx, sy, end.sign()), 0.0);
                count += 1;
            }
        }
        // A long belly hangs up on a crest well short of its middle.
        if spec.frame.long > 0 {
            for z in [-0.5, 0.5] {
                points[count] = (o + Vec3::new(0.0, -h.y, z * h.z), 0.0);
                count += 1;
            }
        }
        let mut wet = 0.0;
        // Where it meets what stands there: the point on the rover, how deep
        // in that is and the way out.
        let mut met: Vec<(Vec3, f32, Vec3)> = Vec::new();
        for (k, (local, radius)) in points.into_iter().take(if still { 0 } else { count }).enumerate() {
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
                        let drag = -v * 70.0 * (depth / ground.surface.sink().max(0.01)).min(1.0);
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
                        // Running water carries the tub with it: it pushes
                        // on as much of the side as is under, and harder
                        // by the square of how fast it is going past.
                        let current = Vec3::new(ground.flow.x, 0.0, ground.flow.y);
                        let past = current - Vec3::new(v.x, 0.0, v.z);
                        let side = h.y * h.z;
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
            // moving through the vent or the blower turning.
            self.draining = self.flooded;
            let pace = if self.flooded { 1.0 / Rover::DRAIN_S } else { (1.0 + 0.25 * speed.abs().min(4.0) + self.drive.fan) / Rover::DRY_S };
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
                draws[Wire::Lamps as usize] += watts * self.fed(Wire::Lamps).max(1.0).powi(2);
            }
        }
        // Each comes off the battery behind it, by way of the converter or not.
        let (mut apart_w, mut converter_w) = (0.0, 0.0);
        for wire in Wire::ALL {
            let watts = draws[wire as usize];
            match self.bus(wire) {
                Some(Bus::Main) => power_w += watts,
                Some(Bus::Apart) => apart_w += watts,
                None => {}
            }
            if spec.loom.converted(wire) {
                converter_w += watts * if wire == Wire::Winch { power::GULPS } else { 1.0 };
            }
        }
        // The generator helps out whichever its own wire runs to, and what is
        // over goes into that.
        let gross = power_w;
        let mut made_w = 0.0;
        if spec.generator {
            let bus = self.bus(Wire::Generator);
            let wants = match bus {
                Some(Bus::Main) => power_w.max(0.0) + engine::takes(self.charge()),
                Some(Bus::Apart) => apart_w + engine::takes(self.apart_wh / power::PACK_WH),
                None => 0.0,
            };
            let at = self.pos + self.rot * crate::kit::Fitting::Generator.room(&spec).0;
            let under = wet > 0.0 && world.ground(at.x, at.z).water.is_some_and(|level| level > at.y);
            self.engine.step(wants, self.up().y, under, dt);
            let gives = self.engine.gives_w;
            match bus {
                Some(Bus::Main) => (power_w, made_w) = (power_w - gives, gives),
                Some(Bus::Apart) => apart_w -= gives,
                None => {}
            }
        }
        // The voltage follows the load about as quickly as a lamp dims.
        let ease = (dt / 0.1).min(1.0);
        let volts = if spec.battery_wh > 0.0 { power::under(self.charge(), spec.both_packs(), power_w) } else { 0.0 };
        self.volts += (volts - self.volts) * ease;
        let apart = power::under(self.apart_wh / power::PACK_WH, false, apart_w);
        self.apart_volts += (apart - self.apart_volts) * ease;
        let behind = self.bus(Wire::Converter).map_or(0.0, |bus| self.bus_volts(bus));
        self.rail += (power::rail(behind, converter_w) - self.rail) * ease;
        self.converter_w = converter_w;
        self.breaker = (self.breaker - dt).max(0.0);
        self.over = if converter_w > power::BREAKER_W { self.over + dt } else { 0.0 };
        if self.over > power::BREAKER_S {
            (self.breaker, self.over) = (power::RESET_S, 0.0);
        }
        // Straight off a battery, the camera picks up all that works on it.
        let noisy = match self.bus(Wire::Camera).filter(|_| !spec.loom.converted(Wire::Camera)) {
            Some(Bus::Main) => gross + made_w - draws[Wire::Camera as usize],
            Some(Bus::Apart) => apart_w - draws[Wire::Camera as usize],
            None => 0.0,
        };
        self.hum += (power::noise(noisy) - self.hum) * ease;
        let draw = apart_w * dt / 3600.0 + self.apart_error_wh;
        let next = (self.apart_wh - draw).clamp(0.0, power::PACK_WH);
        self.apart_error_wh = if next > 0.0 && next < power::PACK_WH { draw - (self.apart_wh - next) } else { 0.0 };
        self.apart_wh = next;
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
