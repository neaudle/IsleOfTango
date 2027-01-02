// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The player's rover: one rigid body on sprung wheels, four of them to begin with.
//!
//! `RoverSpec` is the whole machine as a table of plain numbers, and nothing
//! else in the game knows any other. Change a number and it is a different
//! rover to drive, to load, to push and to look at.
//!
//! `drive` is the pedal, the rack, the springs and the tyres. `body` is the
//! box between them meeting the ground, the water and whatever stands about.

mod assembly;
mod layout;
pub use layout::MountLayout;
pub mod build;
pub use assembly::STOCK;
mod body;
mod clockwork;
mod drive;
pub mod jets;
pub mod legs;
pub mod parts;
mod rest;

use crate::cargo::ItemKind;
use crate::game::DUSK;
use crate::touch::Tread;
use crate::world::{Surface, World};
use glam::{Quat, Vec2, Vec3};

pub const GRAVITY: f32 = 9.81;
/// Adjustable stops on the suspension. The upper stop stays at the frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Ride {
    Low,
    #[default]
    Stock,
    High,
}

impl Ride {
    pub fn strut(self) -> f32 {
        match self {
            Self::Low => 0.07,
            Self::Stock => 0.10,
            Self::High => 0.17,
        }
    }
}

/// Physics step. The game runs four of these per 60 Hz frame.
pub const STEP: f32 = 1.0 / 240.0;

#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct WheelSpec {
    /// Top of the suspension strut, relative to the chassis origin.
    pub attach: Vec3,
    /// On the front rack, with the front share of drive and braking.
    pub steers: bool,
    /// A rear wheel with its own steering knuckle.
    #[serde(default)]
    pub swivel: bool,
    #[serde(default)]
    pub paddle: bool,
    #[serde(default)]
    pub twin: bool,
    /// What it runs on. With no wheel on it there is only the hub.
    pub tyre: Option<Tyre>,
}

/// Radius and half the length of a bare hub, m.
pub(crate) const HUB: f32 = 0.04;

impl WheelSpec {
    pub fn radius(&self) -> f32 {
        self.tyre.map_or(HUB, |t| t.radius)
    }
    /// Width from the tread centre to the edge of one casing.
    pub fn casing_half(&self) -> f32 {
        if self.twin { self.half() * 0.5 } else { self.half() }
    }

    /// Offset of the individual casing from the shared contact centre.
    pub fn casing_offset(&self, outer: bool) -> f32 {
        let from_inner_edge = if outer { 3.0 } else { 1.0 } * self.casing_half();
        self.attach.x.signum() * (from_inner_edge - self.half())
    }

    /// Half the width of the whole contact patch.
    pub fn half(&self) -> f32 {
        self.tyre.map_or(HUB, |t| t.half)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Tyre {
    pub radius: f32,
    /// Half its width.
    pub half: f32,
    /// What it holds next to an ordinary one, on paving and on anything
    /// looser than that.
    pub grip: f32,
    pub loose: f32,
}

impl Tyre {
    const SWIVEL: Self = Self { radius: 0.14, half: 0.065, grip: 1.0, loose: 1.0 };

    /// How well it holds on this when it is dry, as a share of its load.
    pub fn holds(&self, on: Surface) -> f32 {
        on.grip() * if matches!(on, Surface::Asphalt | Surface::Deck) { self.grip } else { self.loose }
    }

    /// Ground pressure relative to the swivel tyre at nominal load.
    /// For similar tyre deflection as a fraction of radius, the length of
    /// the contact patch scales with radius. Impacts can only pack so far.
    pub(crate) fn pressure(&self, load: f32) -> f32 {
        const STOCK: f32 = RoverSpec::STOCK_LOAD / (Tyre::SWIVEL.half * Tyre::SWIVEL.radius);
        (load / (self.half * self.radius * STOCK)).clamp(0.0, 2.5)
    }
}

#[derive(Clone, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct RoverSpec {
    pub mass: f32,
    /// Balance point relative to the chassis origin.
    pub balance: Vec3,
    /// Half size of the body box: x across, y up, z along.
    pub body_half: Vec3,
    /// Centre of the body box relative to the chassis origin.
    pub body_offset: Vec3,
    /// In pairs from the front one back, the left one of each first.
    pub wheels: Vec<WheelSpec>,
    /// How many lengths of frame are linked on behind its own (`parts::Slot::Frame`).
    #[serde(default, skip_serializing_if = "unlinked")]
    pub links: u8,
    #[serde(default)]
    pub ride: Ride,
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
    /// Paddle drums have their own reduction, independent of road gearing, m/s.
    #[serde(default)]
    pub paddle_top: f32,
    /// How much of the pull goes to the front pair, 0..1.
    pub front_share: f32,
    /// How hard the differential works the back pair against each other to
    /// bring the nose round, against how far it is off the bend asked for:
    /// 0 leaves both with the same pull. Not written down when it is 0, as
    /// islands from before there was one do not have it.
    #[serde(default, skip_serializing_if = "is_none")]
    pub vectors: f32,
    /// How much a wind-up motor's spring holds when it is tight, J: 0 for any
    /// other motor.
    #[serde(default, skip_serializing_if = "is_none")]
    pub winds: f32,
    /// All four brakes together, N.
    pub brakes: f32,
    /// Full lock, radians.
    pub lock: f32,
    /// What is bolted to it, in the order of `parts::BOLTS`.
    #[serde(default, skip_serializing_if = "bare")]
    pub bolted: [Option<ItemKind>; 3],
    #[serde(default, skip_serializing_if = "neither")]
    pub pylons: [bool; 2],
    /// How far behind the nose the bed starts, with the arm's foot in front of
    /// it if that leaves room for one, and how high the bed's rails are, m.
    pub bed_front: f32,
    pub rails: f32,
    /// The extension has its own replaceable cargo surface.
    pub rear_bed: Option<ItemKind>,
}

/// Top of the open platform, metres above the chassis origin.
pub const OPEN_TOP: f32 = 0.092;

#[derive(Clone, Copy, Debug)]
pub struct Deck {
    pub front: f32,
    pub back: f32,
    pub floor: f32,
    pub rail: f32,
}

fn is_none(it: &f32) -> bool {
    *it == 0.0
}

fn unlinked(links: &u8) -> bool {
    *links == 0
}

fn neither(pair: &[bool; 2]) -> bool { !pair.contains(&true) }

fn bare(bolted: &[Option<ItemKind>; 3]) -> bool {
    bolted.iter().all(Option::is_none)
}

impl RoverSpec {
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
        self.body_offset.length() + self.body_half.length()
    }

    /// Adjacent railed beds share a floor. The lower open platform stays separate.
    pub fn decks(&self) -> impl Iterator<Item = Deck> {
        let front = self.body_offset.z - self.body_half.z + self.bed_front;
        let joint = self.tail_of(0);
        let back = if self.rear_bed == Some(ItemKind::RearDeck) { self.tail() } else { joint };
        let raised = Deck { front, back, floor: self.body_offset.y + self.body_half.y, rail: self.rails };
        let low = Deck { front: joint, back: self.tail(), floor: OPEN_TOP, rail: 0.0 };
        [(back > front + 0.01).then_some(raised),
         (self.rear_bed == Some(ItemKind::OpenPlatform)).then_some(low)].into_iter().flatten()
    }

    /// Primary loading area, empty when no deck is installed.
    pub fn rack(&self) -> (f32, f32) {
        self.decks().next().map_or((self.tail_of(0), self.tail_of(0)), |d| (d.front, d.back))
    }

    pub fn has_bed(&self) -> bool {
        self.body_offset.z - self.body_half.z + self.bed_front < self.tail_of(0) - 0.01
    }

    /// How far behind the chassis origin the body ends, m.
    pub fn tail(&self) -> f32 {
        self.body_offset.z + self.body_half.z
    }

    /// How far behind it the first frame ends, 0, or one linked on behind that, m.
    pub fn tail_of(&self, frame: u8) -> f32 {
        self.tail() - parts::LINK * (self.links - frame) as f32
    }

    /// How far along the rover each pair of wheels is, from the front one back.
    pub fn axles(&self) -> impl Iterator<Item = f32> + '_ {
        self.wheels.iter().step_by(2).map(|w| w.attach.z)
    }

    /// Whether a point in the rover's own frame is on the bed or in the
    /// stack a load makes on it.
    pub fn over_lid(&self, p: Vec3) -> bool {
        let (o, h) = self.hull();
        let end = if self.rear_bed.is_some() { self.tail() } else { self.tail_of(0) };
        (p.x - o.x).abs() < h.x + 0.05 && p.z > o.z - h.z - 0.05 && p.z < end + 0.05
            && p.y > 0.0 && p.y < h.y + 0.5
    }

    /// Reference load per wheel for ground deformation, N.
    pub(crate) const STOCK_LOAD: f32 = 64.0;

    /// The wheels there are.
    pub fn tyres(&self) -> impl Iterator<Item = &Tyre> + '_ {
        self.wheels.iter().filter_map(|w| w.tyre.as_ref())
    }

    /// What its wheels come to on average, or its hubs if it has none, m.
    pub fn wheel_radius(&self) -> f32 {
        let n = self.tyres().count();
        if n == 0 { HUB } else { self.tyres().map(|t| t.radius).sum::<f32>() / n as f32 }
    }

    /// How well all its tyres between them hold on this when it is dry, as a share of their load.
    pub fn holds(&self, on: Surface) -> f32 {
        self.tyres().map(|t| t.holds(on)).sum::<f32>() / self.tyres().count().max(1) as f32
    }

    /// From the pair that steers to the middle of those that do not, which is
    /// what it turns about.
    pub fn wheelbase(&self) -> f32 {
        let mean = |steers: bool| {
            let (sum, n) = self.wheels.iter().filter(|w| w.steers == steers).fold((0.0, 0.0), |(sum, n), w| (sum + w.attach.z, n + 1.0));
            sum / n
        };
        mean(false) - mean(true)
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
        match self.tyres().count() {
            // Down on its hubs.
            0 => self.ride.strut() + HUB,
            n => self.ride.strut() + self.wheel_radius() - self.mass * GRAVITY / n as f32 / self.spring,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Controls {
    /// -1 full reverse .. 1 full forward. Against the way it is rolling it
    /// is the brake.
    pub throttle: f32,
    /// -1 full left .. 1 full right.
    pub steer: f32,
    pub handbrake: bool,
    /// Operate jets, or engage crab steering on swivels.
    pub jets: bool,
    /// Wind the spring legs. Release to jump.
    pub legs: bool,
}

impl Controls {
    pub const IDLE: Self = Self { throttle: 0.0, steer: 0.0, handbrake: false, jets: false, legs: false };
}

/// A sliding contact, in world space.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Skid {
    /// Top of the loose layer above the load-bearing contact.
    pub surface_point: Vec3,
    pub normal: Vec3,
    pub velocity: Vec3,
}

/// How far up a strut is drawn to put a wheel on it: as far as from the ground, with the
/// belly on it, to where the wheel hangs. m.
const TUCKS: f32 = 0.15;

#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Wheel {
    /// Rad/s, positive rolling forward.
    pub spin: f32,
    /// Accumulated rotation, for drawing.
    pub angle: f32,
    pub compression: f32,
    /// Remaining strut adjustment, m. Negative when lowering the body.
    #[serde(default, skip_serializing_if = "is_none")]
    tucked: f32,
    pub steer: f32,
    /// Normal load, N.
    pub load: f32,
    /// How fast the tyre is sliding over the ground, m/s.
    pub slip: f32,
    /// Wet film between tread and ground, 0..1. The stain lasts longer.
    #[serde(default, skip_serializing_if = "is_none")]
    pub(crate) film: f32,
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
            tucked: 0.0,
            steer: 0.0,
            load: 0.0,
            slip: 0.0,
            film: 0.0,
            skid: None,
            grounded: false,
            surface: Surface::Asphalt,
            over: 0.0,
            bend: Vec2::ZERO,
        }
    }
}

#[derive(Clone, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Rover {
    #[serde(default, skip_serializing_if = "crate::arm::Socket::centred")]
    pub socket: crate::arm::Socket,
    pub spec: RoverSpec,
    /// Fixed chassis origin.
    pub pos: Vec3,
    pub rot: Quat,
    pub vel: Vec3,
    pub ang: Vec3,
    pub wheels: Vec<Wheel>,
    /// Smoothed controls: what the machine is actually doing.
    pub throttle: f32,
    /// Pedal already down at takeoff. The freewheel picks up on a fresh press.
    #[serde(default, skip_serializing_if = "is_none")]
    pub(crate) launch_pedal: f32,
    pub steer: f32,
    pub braking: bool,
    /// The lamp switch, if it has been set against what the dusk relay says.
    pub(crate) head_override: Option<bool>,
    pub odometer: f32,
    /// Share of the hull that is under water, 0..1.
    pub afloat: f32,
    /// Hardest knock in the last step, m/s into something solid.
    pub knock: f32,
    /// The body is touching the ground or a wall.
    pub scraping: bool,
    /// A trailer being drawn in by its bar this step: its wheels roll free.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) hauled: bool,
    /// What there is in the spring of a wind-up motor, J.
    #[serde(default, skip_serializing_if = "is_none")]
    pub(crate) wound: f32,
    /// One fire per mounting point, in parts::BOLTS order.
    #[serde(default, skip_serializing_if = "jets::cold")]
    pub(crate) engines: [jets::Jet; 3],
    #[serde(default, skip_serializing_if = "jets::cold")]
    pub(crate) high_engines: [jets::Jet; 2],
    /// The same for the spring legs.
    #[serde(default, skip_serializing_if = "legs::slack")]
    pub(crate) legs: [legs::Leg; 3],
    /// What cargo and the arm are doing to the chassis this step: a force
    /// through the chassis origin, N, and a torque about it, N m.
    pub push: Vec3,
    pub twist: Vec3,
    /// How long it has stood without stirring (`rest.rs`).
    #[serde(default)]
    pub(crate) rest: rest::Rest,
}

impl Rover {
    /// Parked on its wheels at a spot, facing `heading` (clockwise from north).
    pub fn parked(spec: RoverSpec, world: &World, at: Vec2, heading: f32) -> Rover {
        let n = world.normal(at.x, at.y);
        let rot = Quat::from_rotation_arc(Vec3::Y, n) * Quat::from_rotation_y(-heading);
        let pos = Vec3::new(at.x, world.height(at.x, at.y), at.y) + n * (spec.ride_height() + 0.02);
        Rover {
            socket: Default::default(),
            wheels: vec![Wheel::default(); spec.wheels.len()],
            spec,
            pos,
            rot,
            vel: Vec3::ZERO,
            ang: Vec3::ZERO,
            throttle: 0.0,
            launch_pedal: 0.0,
            steer: 0.0,
            braking: false,
            head_override: None,
            odometer: 0.0,
            afloat: 0.0,
            knock: 0.0,
            scraping: false,
            hauled: false,
            wound: 0.0,
            engines: Default::default(),
            high_engines: Default::default(),
            legs: Default::default(),
            push: Vec3::ZERO,
            twist: Vec3::ZERO,
            rest: Default::default(),
        }
    }

    /// Made to another plan where it stands. Wheels it had already go on turning. One put on
    /// a bare hub goes on with its strut drawn up, and lifts that corner as it is let down.
    pub(crate) fn rebuild(&mut self, spec: RoverSpec) {
        // Keep the hubs still until the adjusters run when play resumes.
        let delta = spec.ride.strut() - self.spec.ride.strut();
        for ((w, was), now) in self.wheels.iter_mut().zip(&self.spec.wheels).zip(&spec.wheels) {
            w.tucked += delta;
            if was.tyre.is_some() != now.tyre.is_some() {
                *w = Wheel { tucked: if now.tyre.is_some() { TUCKS } else { 0.0 }, ..Wheel::default() };
            }
        }
        self.wheels.resize(spec.wheels.len(), Wheel::default());
        self.spec = spec;
        self.stir();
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
    /// Turned faster all at once, about its balance point, N m s.
    pub(crate) fn spin_up(&mut self, twist: Vec3) {
        let more = self.turned_by(twist);
        self.ang += more;
        self.vel -= more.cross(self.centre_of_mass() - self.pos);
    }
    /// A push at `p` that is over at once, N s.
    pub(crate) fn jolt(&mut self, p: Vec3, push: Vec3) {
        self.vel += push / self.spec.mass;
        self.spin_up((p - self.centre_of_mass()).cross(push));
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
        // Floats dip going in off a beach, and come straight up again.
        self.afloat > 0.35 + 0.1 * self.spec.floats()
    }
    /// How far down a wheel hangs with nothing under it, m.
    fn hangs(&self, i: usize) -> f32 {
        self.spec.ride.strut() - self.wheels[i].tucked
    }
    /// A wheel hub, in the rover's own frame.
    pub fn hub_local(&self, i: usize) -> Vec3 {
        self.spec.wheels[i].attach - Vec3::Y * (self.hangs(i) - self.wheels[i].compression)
    }
    /// The same in the world.
    pub fn hub(&self, i: usize) -> Vec3 {
        self.pos + self.rot * self.hub_local(i)
    }
    /// Where a tyre meets the ground under it, or would, in the world.
    pub fn foot(&self, i: usize) -> Vec3 {
        self.hub(i) - self.up() * self.spec.wheels[i].radius()
    }
    /// The shape of a tyre, turned as its wheel is.
    pub(crate) fn tread(&self, i: usize) -> Tread {
        let fit = &self.spec.wheels[i];
        Tread { radius: fit.radius(), half: fit.half(), axle: self.rot * (Quat::from_rotation_y(-self.wheels[i].steer) * Vec3::X) }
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

}
