// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The body of a cooler and the machine inside it, laid out so that it
//! could work. Two frame rails run the length of it and carry everything.
//! Between the wheels the hull comes down over them to a hand off the road:
//! that is where the weight is. The battery stands in a niche in the right
//! flank, strapped in and easy to swap; the left flank is a service hatch
//! with the charge socket in it. The drive's case and the tyre pump are
//! bolted across the tail, where they get the air. Over the wheels the hull
//! is only a shallow insulated tray with a flat lid, a hand above the
//! tyres, so a load rides low. A steel cowl closes the nose. The radio and
//! the tyres' air tank are under it, the crane's foot is bolted down
//! through it to the frame, and a tube guard takes the knocks.
//!
//! The motor in that case turns a shaft down the middle of the rover to a
//! differential between the front wheels, and two half-shafts in rubber boots
//! run out from it, or to one between the back pair. The second drive
//! (`kit.rs`) hangs the same again between the other two, and the diff locks
//! bolt on where the shafts leave.
//!
//! The axles, the drive and the battery come off the player's rover like any
//! other fitting. An end without its axle stands on timber blocks.
//!
//! At each corner a pair of wishbones runs out to the hub with a
//! laid-down spring between them, and the front pair are turned by a servo
//! through a rack and two tie rods. Every link is put between its two ends
//! from the same wheel travel and steering the physics has, so a spring
//! closes up under a load and the rack runs across as the wheels turn; the
//! pump's flywheel spins while the tyres are being filled. Both coolers
//! are built on it, and the guard, tray and tail stand where the body box
//! of the physics does. The trailing axle (`axle`) is the same running gear
//! again on a longer pair of rails, with boards laid over it.

use crate::rest::Settle;
use crate::rover_view::{Fitted, OCHRE};
use crate::scene::srgb;
use bevy::prelude::*;
use std::f32::consts::FRAC_PI_2;
use tango_core::kit::Fitting;
use tango_core::rover::{Rover, RoverSpec};

/// How far up the body box the tray's floor is: the wheels, the drive and
/// the steering work below this.
pub const DECK: f32 = 0.135;
/// Height of the lid, at the top of the body box.
pub const LID: f32 = 0.045;
/// How much of the nose is under the cowl, ahead of the tray.
pub const BAY: f32 = 0.135;
/// Where the drive's case breathes, from the middle of the tail, m.
pub const VENT: Vec3 = Vec3::new(0.05, -0.022, 0.0);
/// The part of the hull that comes down between the wheels: where it starts
/// and stops along the rover. It keeps clear of a front wheel on full lock,
/// and is never too short for the battery.
pub fn waist(spec: &RoverSpec) -> [f32; 2] {
    let grown = spec.frame.out().y;
    [-(0.075 + grown).max(0.055), 0.105 + grown.max(0.0)]
}
/// Half its width, and how far its floor is above the skid plate.
pub fn flank(spec: &RoverSpec) -> f32 {
    spec.body_half.x - 0.003
}
const SILL: f32 = 0.012;
/// Half the width of the cowl over the nose.
pub fn cowl(spec: &RoverSpec) -> f32 {
    spec.body_half.x - 0.015
}

/// Rails run this far out from the middle. A wider frame has them further apart.
fn rail_x(spec: &RoverSpec) -> f32 {
    0.095 + spec.frame.out().x
}
/// Where the wishbones hinge on the frame.
fn pivot_x(spec: &RoverSpec) -> f32 {
    0.112 + spec.frame.out().x
}
/// The hub carrier stands this far inboard of the middle of the tyre.
const CARRIER: f32 = 0.052;
/// How high the shafts run above the skid plate, and how far out from the
/// middle a differential ends.
const SHAFT: f32 = 0.024;
const DIFF_X: f32 = 0.048;
/// The steering arm reaches this far back from the kingpin.
const STEER_ARM: f32 = 0.058;
const COILS: usize = 5;
/// The nose guard's legs stand this far out at the top, and draw in to the
/// second at the frame, so a turned wheel clears them.
fn guard_x(spec: &RoverSpec) -> [f32; 2] {
    [0.185, 0.115].map(|x| x + spec.frame.out().x)
}
/// Turning speed of the tyre pump, rad/s: slow enough to be seen to turn.
const PUMP: f32 = 17.0;

pub struct Look {
    pub frame: Handle<StandardMaterial>,
    pub steel: Handle<StandardMaterial>,
    pub rubber: Handle<StandardMaterial>,
    pub spring: Handle<StandardMaterial>,
    pub strap: Handle<StandardMaterial>,
    /// Grey battery and drive cases, and the bare metal of their fins.
    pub case: Handle<StandardMaterial>,
    pub alloy: Handle<StandardMaterial>,
}

impl Look {
    pub fn new(materials: &mut Assets<StandardMaterial>, frame: u32, spring: u32, strap: u32) -> Self {
        let mut paint = |hex: u32, rough: f32, metal: f32| materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: rough, metallic: metal, ..default() });
        Look {
            frame: paint(frame, 0.75, 0.3),
            steel: paint(0x2b2d30, 0.5, 0.6),
            rubber: paint(0x1b1b1d, 0.95, 0.0),
            spring: paint(spring, 0.5, 0.2),
            strap: paint(strap, 0.9, 0.0),
            case: paint(0x3a3f45, 0.6, 0.1),
            alloy: paint(0x9a9d96, 0.5, 0.5),
        }
    }
}

#[derive(Clone, Copy)]
enum Piece {
    /// One leg of the lower wishbone: -1 ahead of the axle, 1 behind.
    Lower(f32),
    Upper,
    /// The plate on the rail the wishbones and spring hang from.
    Tower,
    Damper,
    Coil(usize),
    /// The wheel's half-shaft out of the differential, and the rubber boot at
    /// its outer end.
    Shaft,
    Boot,
    /// The brake hose, from the carrier up to the frame.
    Hose,
    TieRod,
    /// The bar the servo pushes across.
    Rack,
}

/// Something that moves with a wheel (or, for the rack, with both fronts).
#[derive(Component)]
pub struct Link {
    wheel: usize,
    bot: bool,
    piece: Piece,
    /// Thickness across and along, kept while the length changes.
    girth: Vec2,
}

/// The tyre pump's flywheel, which turns while it is filling them.
#[derive(Component)]
pub struct Flywheel {
    bot: bool,
}

/// What stands between one pair of wheels while the drive turns them, by the
/// first wheel of the pair.
#[derive(Component)]
pub struct Driven(usize);

/// The timbers under one end while its axle is off, a metre high until
/// `blocks` has them reach from the floor to the frame.
#[derive(Component)]
pub struct Blocks(usize);

/// The centre of a hub in the body's own frame, where the tyre is drawn.
pub fn hub(rover: &Rover, i: usize) -> Vec3 {
    let (spec, w) = (&rover.spec, &rover.wheels[i]);
    spec.wheels[i].attach - Vec3::Y * (spec.strut - w.compression + crate::tyre_view::sag(rover, i))
}

/// The front face of the tub, from the middle of the body.
pub fn tub_front(spec: &RoverSpec) -> f32 {
    BAY - spec.body_half.z
}

/// A unit-long piece laid from `a` to `b`.
fn between(a: Vec3, b: Vec3, girth: Vec2) -> Transform {
    let d = b - a;
    let len = d.length().max(1e-4);
    Transform { translation: (a + b) * 0.5, rotation: Quat::from_rotation_arc(Vec3::Y, d / len), scale: Vec3::new(girth.x, len, girth.y) }
}

fn floor(spec: &RoverSpec) -> f32 {
    spec.body_offset.y - spec.body_half.y
}

/// Where the tip of a wheel's steering arm is.
fn steer_tip(rover: &Rover, i: usize) -> Vec3 {
    let sx = rover.spec.wheels[i].attach.x.signum();
    hub(rover, i) + Quat::from_rotation_y(-rover.wheels[i].steer) * Vec3::new(-sx * CARRIER * rover.spec.tyre_scale, 0.0, STEER_ARM)
}

/// How far the servo has pushed the rack to one side.
fn rack_shift(rover: &Rover, z: f32) -> f32 {
    let pair = (0..rover.spec.wheels.len()).filter(|&i| rover.spec.wheels[i].attach.z == z);
    let (mut sum, mut n) = (0.0, 0.0);
    for i in pair {
        let sx = rover.spec.wheels[i].attach.x.signum();
        sum += steer_tip(rover, i).x - (rover.spec.wheels[i].attach.x - sx * CARRIER * rover.spec.tyre_scale);
        n += 1.0;
    }
    if n > 0.0 { sum / n } else { 0.0 }
}

fn front_axle(spec: &RoverSpec) -> f32 {
    spec.wheels.iter().filter(|w| w.steers).map(|w| w.attach.z).fold(0.0, f32::min)
}

/// The two ends of a link this frame.
fn ends(rover: &Rover, link: &Link) -> (Vec3, Vec3) {
    let spec = &rover.spec;
    let w = spec.wheels[link.wheel].attach;
    let sx = w.x.signum();
    // Towards the nearer end of the rover: springs stand there, to be seen.
    let e = w.z.signum();
    let b = floor(spec);
    let (rail, pivot) = (rail_x(spec), pivot_x(spec));
    let hub = hub(rover, link.wheel);
    let carrier = Vec3::new(hub.x - sx * CARRIER * rover.spec.tyre_scale, hub.y, hub.z);
    let lower = |leg: f32| (Vec3::new(sx * pivot, b + 0.016, w.z + leg * 0.034), carrier + Vec3::new(0.0, -0.022, leg * 0.012));
    match link.piece {
        Piece::Lower(leg) => lower(leg),
        Piece::Upper => (Vec3::new(sx * pivot, b + 0.056, w.z), carrier + Vec3::Y * 0.03),
        Piece::Tower => (Vec3::new(sx * (pivot + 0.004), b, w.z), Vec3::new(sx * (pivot + 0.004), b + 0.108, w.z)),
        Piece::Damper | Piece::Coil(_) => {
            let (inner, outer) = lower(e);
            let top = Vec3::new(sx * (pivot + 0.006), b + 0.1, w.z + e * 0.036);
            let foot = inner.lerp(outer, 0.78) + Vec3::Y * 0.006;
            match link.piece {
                Piece::Coil(k) => {
                    // A coil is a short ring partway down, square to the damper.
                    let at = top.lerp(foot, 0.3 + 0.62 * k as f32 / (COILS - 1) as f32);
                    let half = (foot - top).normalize_or_zero() * 0.003;
                    (at - half, at + half)
                }
                _ => (top, foot),
            }
        }
        Piece::Shaft => (Vec3::new(sx * DIFF_X, b + SHAFT, w.z), carrier),
        Piece::Boot => {
            let inner = Vec3::new(sx * DIFF_X, b + SHAFT, w.z);
            (carrier.lerp(inner, 0.3), carrier)
        }
        Piece::Hose => (carrier + Vec3::new(0.0, 0.036, -e * 0.012), Vec3::new(sx * (rail - 0.01), b + 0.068, w.z - e * 0.05)),
        Piece::TieRod => (Vec3::new(rack_shift(rover, w.z) + sx * 0.062, b + 0.05, w.z + STEER_ARM + 0.004), steer_tip(rover, link.wheel)),
        Piece::Rack => {
            let at = Vec3::new(rack_shift(rover, w.z), b + 0.05, w.z + STEER_ARM + 0.004);
            (at - Vec3::X * 0.066, at + Vec3::X * 0.066)
        }
    }
}

/// Puts plain shapes on a machine that do not move against it.
struct Fitter<'a, 'w, 's> {
    commands: &'a mut Commands<'w, 's>,
    meshes: &'a mut Assets<Mesh>,
    root: Entity,
}

impl Fitter<'_, '_, '_> {
    fn put(&mut self, mesh: impl Into<Mesh>, material: &Handle<StandardMaterial>, at: Transform) {
        self.commands.spawn((ChildOf(self.root), Mesh3d(self.meshes.add(mesh.into())), MeshMaterial3d(material.clone()), at));
    }
    fn block(&mut self, size: [f32; 3], material: &Handle<StandardMaterial>, at: Vec3) {
        self.put(Cuboid::from_size(size.into()), material, Transform::from_translation(at));
    }
    /// A round tube from one point to another.
    fn tube(&mut self, a: Vec3, b: Vec3, radius: f32, material: &Handle<StandardMaterial>) {
        self.put(Cylinder::new(radius, 1.0), material, between(a, b, Vec2::ONE));
    }
}

/// Build the frame and all it carries low down under `root`, and hang the
/// links for each wheel on it. Gives what the front and back wheels go under.
pub fn install(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, rover: &Rover, bot: bool, look: &Look) -> [Entity; 2] {
    let spec = &rover.spec;
    // Only the player's rover comes apart.
    let mut off = |fitting: Fitting| {
        let part = commands.spawn((ChildOf(root), Transform::IDENTITY, Visibility::Inherited)).id();
        if !bot {
            commands.entity(part).insert(Fitted(fitting));
        }
        part
    };
    let pairs = [off(Fitting::Front), off(Fitting::Back)];
    let (compressor, gauge) = (off(Fitting::Pump), off(Fitting::Gauge));
    let survey = off(Fitting::SurveyOsd);
    let (drive, battery) = (off(Fitting::Drive), off(Fitting::Battery));
    let (h, o) = (spec.body_half, spec.body_offset);
    let (b, rail, grown) = (floor(spec), rail_x(spec), spec.frame.out());
    let lie = Quat::from_rotation_x(FRAC_PI_2);
    // From here on heights are above the skid plate.
    let at = |x: f32, y: f32, z: f32| Vec3::new(o.x + x, b + y, o.z + z);
    let mut fit = Fitter { commands, meshes, root };
    // Two rails the length of the machine, and the plate that takes the rocks.
    for sx in [-1.0, 1.0] {
        fit.block([0.03, 0.04, h.z * 2.0 + 0.07], &look.frame, at(sx * rail, 0.02, 0.0));
    }
    fit.block([rail * 2.0 + 0.03, 0.006, h.z * 1.2], &look.steel, at(0.0, -0.003, 0.0));
    // Bearers under the hull run out to a step on each side: something to
    // lash to, to lift it by and to be kicked.
    let [fore, aft] = waist(spec);
    let (middle, long) = ((fore + aft) * 0.5, aft - fore);
    for z in [fore + 0.035, aft - 0.035] {
        fit.block([0.47 + grown.x * 2.0, 0.012, 0.024], &look.frame, at(0.0, 0.006, z));
    }
    for z in [-(h.z - 0.035), h.z - 0.02] {
        fit.block([rail * 2.0 + 0.05, 0.03, 0.026], &look.frame, at(0.0, 0.055, z));
    }
    splices(&mut fit, spec, look);
    let (front, back) = (tub_front(spec), h.z);
    // The keel between the rails, from the servo back to the drive: cables,
    // the charger and the motor controllers, shut in out of the wet.
    fit.block([rail * 2.0 - 0.014, DECK - 0.045, 0.31 + grown.y * 2.0], &look.case, at(0.0, (DECK + 0.03) * 0.5, 0.055));
    for sx in [-1.0, 1.0] {
        fit.put(Cylinder::new(0.0105, long - 0.02), &look.steel, Transform::from_translation(at(sx * (0.232 + grown.x), 0.006, middle)).with_rotation(lie));
        // The tray's front legs off the rails.
        fit.block([0.02, DECK - 0.055, 0.02], &look.frame, at(sx * rail, 0.04 + (DECK - 0.055) * 0.5, front + 0.03));
        // A clip turned up at each corner of the tray.
        for z in [front - 0.003, back + 0.003] {
            fit.block([0.05, 0.036, 0.006], &look.steel, at(sx * (h.x - 0.035), DECK + 0.004, z));
        }
    }
    // The battery in its niche in the right flank: the same grey case,
    // yellow band and terminals as a loose one, and one strap to undo.
    fit.root = battery;
    let cell = |y: f32, z: f32| at(h.x - 0.029, SILL + 0.008 + y, 0.015 + z);
    fit.block([0.034, 0.082, 0.138], &look.case, cell(0.041, 0.0));
    fit.block([0.037, 0.018, 0.141], &look.spring, cell(0.036, 0.0));
    fit.block([0.038, 0.01, 0.142], &look.rubber, cell(0.084, 0.0));
    for (z, cap) in [(-0.045, &look.strap), (0.045, &look.steel)] {
        fit.put(Cylinder::new(0.009, 0.012), cap, Transform::from_translation(cell(0.094, z)));
    }
    fit.block([0.005, 0.105, 0.02], &look.strap, cell(0.052, 0.006) + Vec3::X * 0.021);
    fit.block([0.01, 0.026, 0.028], &look.steel, cell(0.07, 0.006) + Vec3::X * 0.023);
    // Its lead, back along the rail to the drive.
    fit.tube(cell(0.096, 0.045), at(0.09 + grown.x, 0.1, 0.23 + grown.y), 0.005, &look.strap);
    fit.root = root;
    // The left flank's hatch came off something else. It has its own hinges
    // and odd bolts, louvres for the charger, and the socket a crank pack
    // plugs into (`people::socket`).
    let door = |y: f32, z: f32| at(-flank(spec) - 0.002, SILL + y, 0.015 + z);
    fit.block([0.006, 0.096, 0.15], &look.frame, door(0.058, 0.0));
    for z in [-0.06, 0.06] {
        fit.block([0.012, 0.012, 0.03], &look.steel, door(0.106, z));
        fit.block([0.009, 0.009, 0.009], &look.alloy, door(0.02, z));
    }
    for k in 0..3 {
        fit.block([0.009, 0.005, 0.045], &look.rubber, door(0.07 + k as f32 * 0.011, 0.038));
    }
    let across = Quat::from_rotation_z(FRAC_PI_2);
    let socket = tango_core::people::socket(spec);
    fit.put(Cylinder::new(0.019, 0.014), &look.spring, Transform::from_translation(socket).with_rotation(across));
    fit.put(Cylinder::new(0.012, 0.018), &look.rubber, Transform::from_translation(socket).with_rotation(across));
    // The tray's floor, narrower under the cowl so the front wheels can turn.
    fit.block([h.x * 2.0, 0.015, back - front], &look.frame, at(0.0, DECK - 0.0075, (front + back) * 0.5));
    fit.block([0.27 + grown.x * 2.0, 0.012, BAY - 0.01], &look.frame, at(0.0, DECK - 0.0075, front - BAY * 0.5 + 0.005));
    // Across the tail, under the tray: the drive's finned case on the
    // right, its vent facing out (`heat_view.rs`), and the tyre pump on the
    // left.
    let y = h.y + VENT.y;
    fit.root = drive;
    fit.block([0.106, 0.07, 0.1], &look.case, at(VENT.x, y, back - 0.05));
    for k in 0..6 {
        fit.block([0.114, 0.078, 0.005], &look.alloy, at(VENT.x, y, back - 0.012 - k as f32 * 0.015));
    }
    // Down from it to the shaft that runs forward under the keel.
    fit.block([0.05, 0.07, 0.04], &look.case, at(0.018, 0.036, back - 0.045));
    let shaft = |z: f32| at(0.0, SHAFT - 0.004, z);
    fit.tube(shaft(back - 0.05), shaft(spec.wheels[2].attach.z - o.z + 0.02), 0.008, &look.alloy);
    if !bot {
        fit.commands.entity(gauge).insert(Transform::from_translation(Fitting::Gauge.room(spec).0));
        crate::things::air_gauge(fit.commands, fit.meshes, materials, gauge);
        fit.commands.entity(survey).insert(Transform::from_translation(Fitting::SurveyOsd.room(spec).0));
        crate::things::survey_board(fit.commands, fit.meshes, materials, survey);
    }
    fit.root = compressor;
    let pump = Fitting::Pump.room(spec).0 + Vec3::Z * 0.05;
    fit.put(Cylinder::new(0.028, 0.075), &look.case, Transform::from_translation(pump - Vec3::Z * 0.052).with_rotation(lie));
    fit.block([0.024, 0.03, 0.03], &look.alloy, pump + Vec3::new(0.0, 0.028, -0.045));
    fit.block([0.05, 0.012, 0.07], &look.frame, pump + Vec3::new(0.0, -0.032, -0.05));
    fit.root = root;
    // The steering servo, hung off the front bearer with its label still on.
    let axle = front_axle(spec) - o.z;
    fit.block([0.07, 0.034, 0.04], &look.rubber, at(0.0, 0.052, axle + STEER_ARM + 0.032));
    fit.block([0.04, 0.016, 0.002], &look.spring, at(0.0, 0.054, axle + STEER_ARM + 0.053));
    // The pump's flywheel, with one painted bar across it to show it turn.
    let wheel = fit.commands.spawn((ChildOf(compressor), Flywheel { bot }, Transform::from_translation(pump + Vec3::Z * 0.004), Visibility::Inherited)).id();
    fit.root = wheel;
    fit.put(Cylinder::new(0.036, 0.01), &look.steel, Transform::from_rotation(lie));
    fit.block([0.062, 0.012, 0.006], &look.spring, Vec3::Z * 0.006);
    fit.put(Cylinder::new(0.01, 0.018), &look.alloy, Transform::from_rotation(lie));

    let bar = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let rod = meshes.add(Cylinder::new(0.5, 1.0));
    for (i, w) in spec.wheels.iter().enumerate().take(4) {
        corner(commands, pairs[i / 2], i, w.steers, bot, look, &bar, &rod);
    }
    for (pair, axle) in [(0, pairs[0]), (2, pairs[1])] {
        let part = commands.spawn((ChildOf(axle), Transform::IDENTITY, Visibility::Inherited)).id();
        if !bot {
            commands.entity(part).insert(Driven(pair));
        }
        differential(commands, meshes, part, spec, pair, bot, look, &rod);
        if pair == 0 {
            // The long shaft to it, from under the back pair.
            let mut fit = Fitter { commands, meshes, root: part };
            let to = |i: usize| Vec3::new(o.x, b + SHAFT - 0.004, spec.wheels[i].attach.z + 0.02);
            fit.tube(to(2), to(0), 0.008, &look.alloy);
        }
        if !bot {
            locks(commands, meshes, materials, part, spec.wheels[pair].attach.z, b, look);
            timbers(commands, meshes, materials, root, pair, spec);
        }
    }
    if let Some(wheel) = spec.wheels.iter().position(|w| w.steers) {
        let link = Link { wheel, bot, piece: Piece::Rack, girth: Vec2::new(0.012, 0.012) };
        commands.spawn((ChildOf(pairs[wheel / 2]), Mesh3d(bar), MeshMaterial3d(look.steel.clone()), Transform::IDENTITY, link));
    }
    pairs
}

/// Where the rails were cut and welded up again: a fishplate bolted over
/// each joint, and a crossmember for every length let in.
fn splices(fit: &mut Fitter, spec: &RoverSpec, look: &Look) {
    let (rail, grown) = (rail_x(spec), spec.frame.out());
    let at = |x: f32, y: f32, z: f32| spec.body_offset + Vec3::new(x, y - spec.body_half.y, z);
    if spec.frame.long != 0 {
        let ends = if grown.y > 0.0 { vec![-grown.y, grown.y] } else { vec![0.0] };
        for sx in [-1.0, 1.0] {
            for z in &ends {
                fit.block([0.005, 0.046, 0.07], &look.steel, at(sx * (rail + 0.0175), 0.02, *z));
                for dz in [-0.022, 0.022] {
                    fit.block([0.008, 0.01, 0.01], &look.alloy, at(sx * (rail + 0.019), 0.022, z + dz));
                }
            }
        }
    }
    for k in 1..spec.frame.long.max(1) {
        let z = grown.y * (k as f32 * 2.0 / spec.frame.long as f32 - 1.0);
        fit.block([rail * 2.0, 0.014, 0.02], &look.steel, at(0.0, 0.008, z));
    }
}

/// Offcuts stacked crosswise under the rails where an axle goes: two along,
/// two across on those, and two along again under the frame.
fn timbers(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, pair: usize, spec: &RoverSpec) {
    let wide = spec.frame.out().x * 2.0;
    let stack = commands.spawn((ChildOf(root), Blocks(pair), Transform::IDENTITY, Visibility::Hidden)).id();
    let wood = [0xa98d5e, 0x8f7750, 0xb79a6a].map(|hex| materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: 0.95, ..default() }));
    let mut fit = Fitter { commands, meshes, root: stack };
    for (k, skew) in [0.05, -0.04, 0.02, -0.03, 0.03, -0.05].into_iter().enumerate() {
        let (layer, side) = (k / 2, if k % 2 == 0 { -1.0 } else { 1.0 });
        let size = if layer == 1 { [0.27 + wide, 0.32, 0.05] } else { [0.055, 0.33, 0.17] };
        let (x, z) = if layer == 1 { (0.0, side * 0.045) } else { (side * rail_x(spec), 0.0) };
        let at = Transform::from_xyz(x, 0.167 + layer as f32 * 0.333, z).with_rotation(Quat::from_rotation_y(skew));
        fit.put(Cuboid::from_size(size.into()), &wood[k % 3], at);
    }
}

/// The finned case between one pair of wheels and the shafts out to them.
#[allow(clippy::too_many_arguments)]
fn differential(commands: &mut Commands, meshes: &mut Assets<Mesh>, root: Entity, spec: &RoverSpec, pair: usize, bot: bool, look: &Look, rod: &Handle<Mesh>) {
    let (b, z) = (floor(spec), spec.wheels[pair].attach.z);
    let across = Quat::from_rotation_z(FRAC_PI_2);
    let mut fit = Fitter { commands, meshes, root };
    let middle = Vec3::new(0.0, b + SHAFT, z);
    fit.put(Cylinder::new(0.031, 0.06), &look.case, Transform::from_translation(middle).with_rotation(across));
    fit.put(Cylinder::new(0.016, DIFF_X * 2.0), &look.steel, Transform::from_translation(middle).with_rotation(across));
    for x in [-0.024, -0.008, 0.008, 0.024] {
        fit.put(Cylinder::new(0.035, 0.004), &look.alloy, Transform::from_translation(middle + Vec3::X * x).with_rotation(across));
    }
    // Its snout, towards the shaft, and the filler plug.
    fit.put(Cylinder::new(0.016, 0.05), &look.case, Transform::from_translation(middle + Vec3::Z * 0.035).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
    fit.block([0.012, 0.008, 0.012], &look.spring, middle + Vec3::Y * 0.035);
    for wheel in [pair, pair + 1] {
        for (piece, material, wide) in [(Piece::Shaft, &look.alloy, 0.014), (Piece::Boot, &look.rubber, 0.028)] {
            commands.spawn((ChildOf(root), Mesh3d(rod.clone()), MeshMaterial3d(material.clone()), Transform::IDENTITY, Link { wheel, bot, piece, girth: Vec2::splat(wide) }));
        }
    }
}

/// The diff locks, one clutch where each shaft leaves: a collar in the paint
/// of the buggy they came off, and the solenoid that throws it.
fn locks(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, z: f32, b: f32, look: &Look) {
    let part = commands.spawn((ChildOf(root), Fitted(Fitting::Locks), Transform::from_xyz(0.0, b + SHAFT, z), Visibility::Hidden)).id();
    let paint = materials.add(StandardMaterial { base_color: srgb(OCHRE), perceptual_roughness: 0.7, ..default() });
    let across = Quat::from_rotation_z(FRAC_PI_2);
    let mut fit = Fitter { commands, meshes, root: part };
    fit.put(Cylinder::new(0.026, 0.016), &paint, Transform::from_xyz(0.042, 0.0, 0.0).with_rotation(across));
    fit.put(Cylinder::new(0.012, 0.05), &look.steel, Transform::from_xyz(0.03, 0.044, -0.012).with_rotation(across));
    fit.block([0.008, 0.045, 0.012], &paint, Vec3::new(0.046, 0.024, -0.012));
    fit.tube(Vec3::new(0.004, 0.044, -0.012), Vec3::new(-0.03, 0.05, 0.05), 0.0035, &look.strap);
}

/// The links that hold one wheel. `sync` lays them where they belong.
#[allow(clippy::too_many_arguments)]
fn corner(commands: &mut Commands, root: Entity, i: usize, steers: bool, bot: bool, look: &Look, bar: &Handle<Mesh>, rod: &Handle<Mesh>) {
    let mut link = |wheel: usize, piece: Piece, mesh: &Handle<Mesh>, material: &Handle<StandardMaterial>, girth: Vec2| {
        commands.spawn((ChildOf(root), Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), Transform::IDENTITY, Link { wheel, bot, piece, girth }));
    };
    {
        link(i, Piece::Tower, bar, &look.steel, Vec2::new(0.012, 0.1));
        for leg in [-1.0, 1.0] {
            link(i, Piece::Lower(leg), bar, &look.frame, Vec2::new(0.016, 0.014));
        }
        link(i, Piece::Upper, bar, &look.frame, Vec2::new(0.014, 0.02));
        link(i, Piece::Damper, rod, &look.steel, Vec2::splat(0.012));
        for k in 0..COILS {
            link(i, Piece::Coil(k), rod, &look.spring, Vec2::splat(0.034));
        }
        link(i, Piece::Hose, rod, &look.rubber, Vec2::splat(0.007));
        if steers {
            link(i, Piece::TieRod, rod, &look.steel, Vec2::splat(0.008));
        }
    }
}

/// The trailing axle under `root`: rails that carry the frame's on past the
/// bumper, boards at the height of the lid and the running gear of its two
/// wheels. It came off another machine and nobody has painted it to match.
pub fn axle(commands: &mut Commands, meshes: &mut Assets<Mesh>, root: Entity, spec: &RoverSpec, look: &Look, boards: &[Handle<StandardMaterial>; 2]) {
    use tango_core::kit::axle::DECK as LONG;
    let (behind, rail) = (spec.trailing(), rail_x(spec));
    let (h, o) = (spec.body_half, spec.body_offset);
    let tail = h.z + LONG;
    let at = |x: f32, y: f32, z: f32| Vec3::new(o.x + x, floor(spec) + y, o.z + z);
    let top = h.y * 2.0;
    let mut fit = Fitter { commands, meshes, root };
    for sx in [-1.0, 1.0] {
        // The rails lap over the ends of the old ones, on two bolts each.
        fit.block([0.022, 0.036, LONG + 0.06], &look.frame, at(sx * (rail - 0.026), 0.02, h.z + LONG * 0.5));
        for z in [h.z - 0.012, h.z + 0.012] {
            fit.block([0.012, 0.014, 0.014], &look.alloy, at(sx * (rail - 0.04), 0.02, z));
        }
        // Legs up to the boards, clear of the springs, and a brace on each.
        for z in [h.z + 0.045, tail - 0.012] {
            fit.block([0.018, top - 0.05, 0.018], &look.frame, at(sx * (rail - 0.026), 0.036 + (top - 0.05) * 0.5, z));
        }
        fit.tube(at(sx * (rail - 0.026), 0.05, h.z + 0.05), at(sx * (rail - 0.026), top - 0.03, tail - 0.02), 0.005, &look.steel);
        // A mudguard of bent sheet over the inside of each wheel.
        fit.block([0.012, 0.03, 0.2], &look.frame, at(sx * (h.x - 0.008), top - 0.036, behind));
    }
    for z in [h.z + 0.045, tail - 0.012] {
        fit.block([h.x * 2.0 - 0.02, 0.014, 0.024], &look.frame, at(0.0, top - 0.022, z));
    }
    // Four boards, no two off the same crate, with gaps between.
    let wide = (h.x * 2.0) / 4.0;
    for k in 0..4 {
        let long = LONG - 0.012 - [0.0, 0.006, 0.002, 0.009][k];
        let mid = at((k as f32 - 1.5) * wide, top - 0.0075, h.z + 0.012 + long * 0.5);
        fit.block([wide - 0.007, 0.015, long], &boards[k % 2], mid);
        for z in [h.z + 0.045, tail - 0.022] {
            fit.block([0.009, 0.002, 0.009], &look.steel, Vec3::new(mid.x, o.y + h.y + 0.0005, o.z + z));
        }
    }
    // The bumper, out at the new tail.
    fit.block([h.x * 2.0 + 0.1, 0.035, 0.03], &look.frame, at(0.0, 0.02, tail + 0.035));
    // The second servo and rack stay in place even when pinned straight.
    fit.block([0.07, 0.034, 0.04], &look.rubber, at(0.0, 0.052, behind + STEER_ARM + 0.032));
    fit.block([0.04, 0.016, 0.002], &look.spring, at(0.0, 0.054, behind + STEER_ARM + 0.053));
    // It has a motor of its own, on the end of its differential; the lead is
    // strapped along a rail to the drive.
    fit.put(Cylinder::new(0.03, 0.07), &look.case, Transform::from_translation(at(0.0, SHAFT, behind - 0.055)).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
    fit.tube(at(0.05, 0.045, h.z - 0.02), at(0.05, 0.045, behind), 0.006, &look.strap);
    let bar = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let rod = meshes.add(Cylinder::new(0.5, 1.0));
    let link = Link { wheel: 4, bot: false, piece: Piece::Rack, girth: Vec2::splat(0.012) };
    commands.spawn((ChildOf(root), Mesh3d(bar.clone()), MeshMaterial3d(look.steel.clone()), Transform::IDENTITY, link));
    for i in [4, 5] {
        corner(commands, root, i, true, false, look, &bar, &rod);
    }
    let mut six = spec.clone();
    six.wheels.truncate(4);
    six.wheels.extend(tango_core::kit::axle::wheels(behind, true));
    differential(commands, meshes, root, &six, 4, false, look, &rod);
}

/// What turns with a wheel but does not roll: the carrier the wishbones
/// hold, the brake's back plate and, on a steered wheel, its arm.
pub fn carrier(commands: &mut Commands, meshes: &mut Assets<Mesh>, wheel: Entity, sx: f32, steers: bool, look: &Look) {
    let side = Quat::from_rotation_z(FRAC_PI_2);
    let mut fit = Fitter { commands, meshes, root: wheel };
    fit.put(Cylinder::new(0.046, 0.008), &look.steel, Transform::from_xyz(-sx * 0.04, 0.0, 0.0).with_rotation(side));
    fit.put(Cylinder::new(0.03, 0.014), &look.frame, Transform::from_xyz(-sx * 0.046, 0.0, 0.0).with_rotation(side));
    fit.block([0.012, 0.082, 0.03], &look.steel, Vec3::new(-sx * CARRIER, 0.003, 0.0));
    if steers {
        fit.block([0.012, 0.012, STEER_ARM + 0.008], &look.steel, Vec3::new(-sx * CARRIER, 0.0, STEER_ARM * 0.5));
    }
}

/// The hull itself: the shallow tray over the wheels, its lid and the dark
/// seam between, and the flanks that come down between the wheels.
#[allow(clippy::too_many_arguments)]
pub fn tub(commands: &mut Commands, meshes: &mut Assets<Mesh>, root: Entity, spec: &RoverSpec, look: &Look, body: &Handle<StandardMaterial>, lid: &Handle<StandardMaterial>) {
    let (h, o) = (spec.body_half, spec.body_offset);
    let long = h.z - tub_front(spec);
    let at = |y: f32| o + Vec3::new(0.0, y, BAY * 0.5);
    let mut fit = Fitter { commands, meshes, root };
    fit.block([h.x * 2.0, h.y * 2.0 - LID - DECK, long], body, at((DECK - LID) * 0.5));
    fit.block([h.x * 2.0 + 0.02, LID, long + 0.02], lid, at(h.y - LID * 0.5));
    fit.block([h.x * 2.0 + 0.024, 0.01, long + 0.024], &look.steel, at(h.y - LID));
    // A hull let out to fit has the new sheet riveted in, and nobody has
    // painted it.
    let grown = spec.frame.out();
    if grown.y > 0.0 {
        for sx in [-1.0, 1.0] {
            let tall = h.y * 2.0 - LID - DECK - 0.004;
            let side = |z: f32| at((DECK - LID) * 0.5) + Vec3::new(sx * (h.x + 0.001), 0.0, z);
            fit.block([0.005, tall, grown.y * 2.0], &look.alloy, side(0.0));
            for z in [-grown.y + 0.008, grown.y - 0.008] {
                for y in [-0.3, 0.3] {
                    fit.block([0.009, 0.006, 0.006], &look.steel, side(z) + Vec3::Y * tall * y);
                }
            }
            fit.block([0.004, LID - 0.012, grown.y * 2.0], &look.alloy, at(h.y - LID * 0.5) + Vec3::X * sx * (h.x + 0.0105));
        }
    }
    if grown.x > 0.0 {
        fit.block([grown.x * 2.0, LID - 0.012, 0.004], &look.alloy, at(h.y - LID * 0.5) + Vec3::Z * (long * 0.5 + 0.0105));
        fit.block([grown.x * 2.0, 0.002, long + 0.018], &look.alloy, at(h.y + 0.0004));
    }
    // Shut on the left, open round the battery on the right.
    let ([fore, aft], flank) = (waist(spec), flank(spec));
    let (middle, wide) = ((fore + aft) * 0.5, aft - fore);
    let tall = DECK - SILL;
    let low = |x: f32, y: f32, z: f32| Vec3::new(o.x + x, floor(spec) + SILL + y, o.z + z);
    let inner = rail_x(spec) + 0.02;
    fit.block([flank - inner, tall, wide], body, low(-(flank + inner) * 0.5, tall * 0.5, middle));
    fit.block([0.036, tall, wide], &look.rubber, low(inner + 0.018, tall * 0.5, middle));
    let (depth, x) = (flank - inner, (flank + inner) * 0.5);
    fit.block([depth, 0.008, wide], body, low(x, 0.004, middle));
    fit.block([depth, 0.014, wide], body, low(x, tall - 0.007, middle));
    for z in [fore + 0.008, aft - 0.008] {
        fit.block([depth, tall, 0.016], body, low(x, tall * 0.5, z));
    }
}

/// The nose: a pressed steel cowl off the old frame, with the radio and the
/// air tank under it. The top is clear, so a load can lie over it when no
/// crane is bolted there. A tube guard stands round it where the
/// nose of the body box is.
pub fn bay(commands: &mut Commands, meshes: &mut Assets<Mesh>, root: Entity, spec: &RoverSpec, look: &Look) {
    let (h, o) = (spec.body_half, spec.body_offset);
    let (top, deck) = (o.y + h.y, floor(spec) + DECK);
    let (cowl, head) = (cowl(spec), guard_x(spec)[0]);
    let nose = o.z - h.z + 0.009;
    let back = o.z + tub_front(spec) - 0.022;
    let mut fit = Fitter { commands, meshes, root };
    let (fore, aft) = (o.z - h.z + 0.004, o.z + tub_front(spec) - 0.012);
    let (mid, long) = ((fore + aft) * 0.5, aft - fore);
    let tall = top - 0.006 - deck;
    fit.block([cowl * 2.0, tall, long], &look.frame, Vec3::new(o.x, deck + tall * 0.5, mid));
    // Below it, between the front wheels, a plate off the rails.
    fit.block([0.2, 0.1, 0.006], &look.steel, Vec3::new(o.x, deck - 0.045, fore + 0.004));
    for sx in [-1.0, 1.0] {
        let [low, bend, head] = guard(spec, sx);
        let rear = Vec3::new(head.x, head.y, back);
        for (a, b) in [(low, bend), (bend, head), (head, rear)] {
            fit.tube(a, b, 0.0085, &look.steel);
        }
        for joint in [bend, head, rear] {
            fit.put(Sphere::new(0.0095), &look.steel, Transform::from_translation(joint));
        }
        // Ribs pressed into the top of it, to stand a thing on.
        for k in 0..3 {
            fit.block([0.11, 0.006, 0.014], &look.steel, Vec3::new(o.x + sx * 0.115, top - 0.004, mid - 0.034 + k as f32 * 0.034));
        }
    }
    fit.tube(Vec3::new(o.x - head, top - 0.0085, nose), Vec3::new(o.x + head, top - 0.0085, nose), 0.0085, &look.steel);
    // The radio breathes on the right. On the left is the tyres' filler,
    // with its cap, and a bolted patch where the cowl once cracked.
    for k in 0..3 {
        fit.block([0.004, 0.007, 0.066], &look.rubber, Vec3::new(o.x + cowl, deck + 0.022 + k as f32 * 0.015, mid));
    }
    let across = Quat::from_rotation_z(FRAC_PI_2);
    let filler = Vec3::new(o.x - cowl, deck + 0.036, mid - 0.03);
    fit.put(Cylinder::new(0.014, 0.012), &look.alloy, Transform::from_translation(filler).with_rotation(across));
    fit.put(Cylinder::new(0.009, 0.024), &look.spring, Transform::from_translation(filler).with_rotation(across));
    fit.block([0.004, 0.044, 0.046], &look.alloy, Vec3::new(o.x - cowl, deck + 0.036, mid + 0.026));
    // The radio's lead runs out to the camera on the right cheek.
    fit.tube(Vec3::new(o.x + 0.1, top - 0.02, fore), spec.lens() + Vec3::Z * 0.05, 0.005, &look.rubber);
}

/// One side of the nose guard: off the rail end, out over the wheel, and up
/// the corner of the cowl.
fn guard(spec: &RoverSpec, sx: f32) -> [Vec3; 3] {
    let (h, o) = (spec.body_half, spec.body_offset);
    let nose = o.z - h.z + 0.009;
    let at = |x: f32, y: f32| Vec3::new(o.x + sx * x, y, nose);
    let [head, foot] = guard_x(spec);
    [at(foot, floor(spec) + 0.03), at(head, floor(spec) + DECK + 0.045), at(head, o.y + h.y - 0.0085)]
}

fn sync(play: Res<crate::Play>, mut links: Query<(&Link, &mut Transform)>) {
    for (link, mut at) in &mut links {
        let rover = if link.bot {
            let Some(bot) = &play.game.bot else { continue };
            &bot.rover
        } else {
            &play.game.rover
        };
        // The trailing axle is off, and its links with it.
        if link.wheel >= rover.wheels.len() {
            continue;
        }
        let (a, b) = ends(rover, link);
        at.settle(between(a, b, link.girth));
    }
}

/// Show the running gear between the pairs the drive turns, and stand an end
/// with no axle on its blocks.
fn blocks(play: Res<crate::Play>, mut driven: Query<(&Driven, &mut Visibility), Without<Blocks>>, mut stacks: Query<(&Blocks, &mut Visibility, &mut Transform)>) {
    let rover = &play.game.rover;
    let shown = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
    for (pair, mut visibility) in &mut driven {
        visibility.set_if_neq(shown(rover.spec.wheels[pair.0].driven));
    }
    for (pair, mut visibility, mut at) in &mut stacks {
        visibility.set_if_neq(shown(!rover.spec.axles[pair.0 / 2]));
        // The wheels it is waiting for would touch the ground here.
        let foot = (hub(rover, pair.0) + hub(rover, pair.0 + 1)).y * 0.5 - rover.spec.wheel_radius + crate::tyre_view::sag(rover, pair.0);
        let top = floor(&rover.spec);
        at.settle(Transform::from_xyz(0.0, foot, rover.spec.wheels[pair.0].attach.z).with_scale(Vec3::new(1.0, (top - foot).max(0.01), 1.0)));
    }
}

/// Turn the flywheel of any pump that is filling tyres.
fn pump(play: Res<crate::Play>, time: Res<Time>, mut wheels: Query<(&Flywheel, &mut Transform)>) {
    if play.paused || play.waiting {
        return;
    }
    let dt = play.fixed_dt.unwrap_or(time.delta_secs()).min(0.1);
    for (wheel, mut at) in &mut wheels {
        let rover = if wheel.bot { play.game.bot.as_ref().map(|b| &b.rover) } else { Some(&play.game.rover) };
        if rover.is_some_and(Rover::pumping) {
            at.rotate_local_z(-PUMP * dt);
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (sync, blocks, pump).in_set(crate::Stage::Show));
}

#[cfg(test)]
mod tests {
    use super::*;
    use tango_core::world::Surface;
    use tango_core::{game::Game, rover::Controls, world::World};

    fn parked() -> Rover {
        let mut game = Game::in_world(World::bench(Surface::Asphalt, 0.0, 0.0).into(), Vec2::splat(1000.0), 0.0);
        game.tick(&Controls::default(), 0.5);
        game.rover
    }

    fn span(rover: &Rover, wheel: usize, piece: Piece) -> (Vec3, Vec3) {
        let (a, b) = ends(rover, &Link { wheel, bot: false, piece, girth: Vec2::ONE });
        assert!(a.is_finite() && b.is_finite());
        (a, b)
    }

    fn length(rover: &Rover, wheel: usize, piece: Piece) -> f32 {
        let (a, b) = span(rover, wheel, piece);
        a.distance(b)
    }

    #[test]
    fn a_spring_closes_up_as_its_wheel_comes_up() {
        let mut rover = parked();
        let rest = length(&rover, 2, Piece::Damper);
        let gap = |r: &Rover| span(r, 2, Piece::Coil(1)).0.distance(span(r, 2, Piece::Coil(2)).0);
        let open = gap(&rover);
        let other = length(&rover, 3, Piece::Damper);
        rover.wheels[2].compression += 0.04;
        let loaded = length(&rover, 2, Piece::Damper);
        assert!(loaded < rest - 0.012, "spring {rest} -> {loaded}");
        assert!(gap(&rover) < open, "the coils stand closer together");
        // The other corners are left alone.
        assert_eq!(length(&rover, 3, Piece::Damper), other);
    }

    #[test]
    fn the_rack_runs_across_and_the_tie_rods_keep_their_length() {
        let mut rover = parked();
        for i in 0..2 {
            rover.wheels[i].steer = 0.0;
        }
        let straight = [length(&rover, 0, Piece::TieRod), length(&rover, 1, Piece::TieRod)];
        assert!(rack_shift(&rover, front_axle(&rover.spec)).abs() < 1e-4);
        let mut shifts = Vec::new();
        for steer in [-0.6, 0.6] {
            for i in 0..2 {
                rover.wheels[i].steer = steer;
            }
            shifts.push(rack_shift(&rover, front_axle(&rover.spec)));
            for i in 0..2 {
                let now = length(&rover, i, Piece::TieRod);
                assert!((now - straight[i]).abs() < straight[i] * 0.12, "tie rod {i} at {steer}: {} -> {now}", straight[i]);
            }
        }
        assert!(shifts[0] * shifts[1] < 0.0 && shifts[0].abs() > 0.02, "rack {shifts:?}");
    }

    #[test]
    fn the_running_gear_stays_under_the_tray_and_off_the_road() {
        let mut rover = parked();
        let deck = floor(&rover.spec) + DECK;
        let road = (0..4).map(|i| hub(&rover, i).y).fold(f32::MAX, f32::min) - rover.spec.wheel_radius;
        for bump in [0.0, 0.04] {
            for w in &mut rover.wheels {
                w.compression += bump;
            }
            for wheel in 0..4 {
                for piece in [Piece::Lower(-1.0), Piece::Lower(1.0), Piece::Upper, Piece::Tower, Piece::Damper, Piece::Hose, Piece::Shaft] {
                    let (a, b) = span(&rover, wheel, piece);
                    for end in [a, b] {
                        // Inboard of the tyre it must be below the tray.
                        assert!(end.x.abs() > rover.spec.body_half.x - 0.005 || end.y <= deck - 0.015, "{wheel}: {end} is up in the tray");
                        assert!(end.y > road + 0.05, "{wheel}: {end} drags on the road at {road}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_turned_front_wheel_clears_the_nose_guard() {
        let mut rover = parked();
        let lock = rover.spec.max_steer;
        for steer in [-lock, 0.0, lock] {
            for i in 0..2 {
                rover.wheels[i].steer = steer;
                let (at, sx) = (hub(&rover, i), rover.spec.wheels[i].attach.x.signum());
                let [low, bend, head] = guard(&rover.spec, sx);
                for (a, b) in [(low, bend), (bend, head)] {
                    for k in 0..=20 {
                        // The tube in the wheel's own frame: x along the axle.
                        let p = Quat::from_rotation_y(steer) * (a.lerp(b, k as f32 / 20.0) - at);
                        let inside = p.x.abs() < 0.041 + 0.0085 && p.yz().length() < rover.spec.wheel_radius + 0.0085;
                        assert!(!inside, "wheel {i} at {steer} rubs the guard at {p}");
                    }
                }
            }
        }
    }
}
