// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's body and the machine under it. It is the front half of a small
//! van with a flat bed where the back half was: a rounded tub in two paints,
//! worn soft at every corner, with big round lamps and a boarded bed for
//! whatever Chompy picks up. A mudguard rides on each wheel, and nods and
//! turns with it.
//!
//! Slung on either side between the wheels are the battery, strapped in where
//! it is easy to swap, and the box with the charge socket. The motor's finned
//! case breathes out of the tail. A pair of wishbones runs out to each hub
//! with a laid-down spring between them, and the front pair are turned by a
//! servo through a rack and two tie rods. Every link is put between its two
//! ends from the same wheel travel and steering the physics has, so a spring
//! closes up under a load and the rack runs across as the wheels turn.
//!
//! Each part from `kit.rs` can be seen on it, in the colour it had on the
//! floor (`things/kinds/`), and goes by the `Build` and not by the part.

use crate::rest::Settle;
use crate::scene::srgb;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::f32::consts::FRAC_PI_2;
use tango_core::rover::{Build, Rover, RoverSpec};

/// How far up the body box the running gear works.
#[cfg(test)]
const DECK: f32 = 0.135;
/// How thick the deck is, at the top of the body box.
pub const LID: f32 = 0.02;
/// How much of the nose is ahead of the deck.
pub const BAY: f32 = 0.135;
/// Where the drive's case breathes, from the middle of the tail, m.
pub const VENT: Vec3 = Vec3::new(0.05, -0.022, 0.0);
/// Half the width of the tub at the belt and above, and below it, where a
/// front wheel comes in on full lock.
pub const BELT: f32 = 0.144;
const WAIST: f32 = 0.134;
/// How high the belt runs above the middle of the body.
const BELT_Y: f32 = 0.006;
/// The battery on the right and the socket's box on the left: where they
/// start and stop along the rover. They keep clear of a front wheel on full
/// lock.
pub const SLUNG: [f32; 2] = [-0.07, 0.1];
/// How far out they reach.
pub fn flank(spec: &RoverSpec) -> f32 {
    spec.body_half.x - 0.004
}
/// Rails run this far out from the middle.
const RAIL: f32 = 0.095;
/// Where the wishbones hinge on the frame.
const PIVOT: f32 = 0.112;
/// The hub carrier stands this far inboard of the middle of the tyre.
const CARRIER: f32 = 0.066;
/// How high the shafts run above the skid plate, and how far out from the
/// middle a differential ends.
const SHAFT: f32 = 0.024;
const DIFF_X: f32 = 0.048;
/// The steering arm reaches this far back from the kingpin.
const STEER_ARM: f32 = 0.058;
const COILS: usize = 5;
/// The bumper is this far out, half its width, and stands on two brackets.
const BUMPER: f32 = 0.118;

pub struct Look {
    pub frame: Handle<StandardMaterial>,
    pub steel: Handle<StandardMaterial>,
    pub rubber: Handle<StandardMaterial>,
    pub spring: Handle<StandardMaterial>,
    pub strap: Handle<StandardMaterial>,
    /// Grey battery and drive cases, and the bare metal of their fins.
    pub case: Handle<StandardMaterial>,
    pub alloy: Handle<StandardMaterial>,
    /// The two paints of the tub, and the same cream on the odd box.
    pub paint: Handle<StandardMaterial>,
    pub cream: Handle<StandardMaterial>,
    /// The windings of a hot motor, and the drum of a winch.
    pub hot: Handle<StandardMaterial>,
    pub winch: Handle<StandardMaterial>,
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
            paint: paint(0x2f8f8a, 0.5, 0.0),
            cream: paint(0xece2c8, 0.55, 0.0),
            hot: paint(0xb8382a, 0.45, 0.3),
            winch: paint(0x5d6b3a, 0.6, 0.15),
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
    piece: Piece,
    /// Thickness across and along, kept while the length changes.
    girth: Vec2,
}

/// The centre of a hub in the body's own frame, where the tyre is drawn.
pub fn hub(rover: &Rover, i: usize) -> Vec3 {
    let (spec, w) = (&rover.spec, &rover.wheels[i]);
    spec.wheels[i].attach - Vec3::Y * (spec.strut - w.compression + crate::tyre_view::sag(rover, i))
}

/// The front edge of the deck, from the middle of the body.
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
    hub(rover, i) + Quat::from_rotation_y(-rover.wheels[i].steer) * Vec3::new(-sx * CARRIER, 0.0, STEER_ARM)
}

/// How far the servo has pushed the rack to one side.
fn rack_shift(rover: &Rover, z: f32) -> f32 {
    let pair = (0..rover.spec.wheels.len()).filter(|&i| rover.spec.wheels[i].attach.z == z);
    let (mut sum, mut n) = (0.0, 0.0);
    for i in pair {
        let sx = rover.spec.wheels[i].attach.x.signum();
        sum += steer_tip(rover, i).x - (rover.spec.wheels[i].attach.x - sx * CARRIER);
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
    let (rail, pivot) = (RAIL, PIVOT);
    let hub = hub(rover, link.wheel);
    let carrier = Vec3::new(hub.x - sx * CARRIER, hub.y, hub.z);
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
/// links for each wheel on it.
pub fn install(commands: &mut Commands, meshes: &mut Assets<Mesh>, root: Entity, rover: &Rover, look: &Look) {
    let spec = &rover.spec;
    let (h, o) = (spec.body_half, spec.body_offset);
    let b = floor(spec);
    // From here on heights are above the skid plate.
    let at = |x: f32, y: f32, z: f32| Vec3::new(o.x + x, b + y, o.z + z);
    let mut fit = Fitter { commands, meshes, root };
    // The tub: teal below the belt and cream above it, and a plate under it
    // for the rocks.
    let belt = o.y + BELT_Y;
    let (low, high) = (b + 0.012, o.y + h.y - LID - 0.001);
    let hull = |half: f32, from: f32, to: f32, long: f32| Vec3::new(half, (to - from) * 0.5, long);
    let mid = |from: f32, to: f32, z: f32| Transform::from_xyz(o.x, (from + to) * 0.5, o.z + z);
    fit.put(loaf(hull(WAIST, low, belt + 0.03, h.z - 0.004), 0.045), &look.paint, mid(low, belt + 0.03, 0.0));
    fit.put(loaf(hull(BELT, belt, high, h.z - 0.012), 0.032), &look.cream, mid(belt, high, 0.0));
    fit.put(loaf(Vec3::new(BELT + 0.002, 0.005, h.z - 0.009), 0.0049), &look.steel, Transform::from_xyz(o.x, belt + 0.004, o.z));
    fit.block([0.16, 0.006, h.z * 1.2], &look.steel, at(0.0, 0.009, 0.0));
    let back = h.z;
    // A longer pair of rails is a longer tub: a length let in at either end,
    // with the joins strapped in the orange they came in.
    let longer = h.z - Build::default().length * 0.5;
    if longer > 0.01 {
        for z in [longer - h.z + 0.03, h.z - longer - 0.02] {
            fit.put(loaf(hull(BELT + 0.004, belt - 0.004, high + 0.0005, 0.017), 0.012), &look.strap, mid(belt - 0.004, high, z));
            fit.put(loaf(hull(WAIST + 0.004, low - 0.003, belt, 0.017), 0.012), &look.strap, mid(low - 0.003, belt, z));
            for sx in [-1.0, 1.0] {
                for y in [0.02, 0.05] {
                    fit.put(Cylinder::new(0.006, 0.006), &look.alloy, Transform::from_xyz(o.x + sx * (BELT + 0.005), belt + y, o.z + z).with_rotation(Quat::from_rotation_z(FRAC_PI_2)));
                }
            }
        }
    }
    // The battery, slung out on the right between the wheels: the same grey
    // case, yellow band and terminals as a loose one, and one strap to undo.
    let [fore, aft] = SLUNG;
    let (middle, long) = ((fore + aft) * 0.5, aft - fore);
    let out = flank(spec);
    let cell = |y: f32, z: f32| at(out - 0.034, 0.022 + y, middle + z);
    // A lamp pack is half as tall again, in the white of the lighthouse it
    // came out of, with the glass still in its door.
    let big = spec.build.pack.wh > Build::default().pack.wh;
    let (tall, case) = if big { (0.142, &look.cream) } else { (0.088, &look.case) };
    fit.block([0.09, 0.008, long], &look.frame, at(out - 0.045, 0.014, middle));
    fit.block([0.064, tall, long - 0.02], case, cell(tall * 0.5, 0.0));
    fit.block([0.068, 0.022, long - 0.017], if big { &look.hot } else { &look.spring }, cell(0.042, 0.0));
    fit.block([0.067, 0.01, long - 0.016], &look.rubber, cell(tall + 0.002, 0.0));
    if big {
        fit.put(Cylinder::new(0.022, 0.008), &look.steel, Transform::from_translation(cell(0.092, 0.0) + Vec3::X * 0.033).with_rotation(Quat::from_rotation_z(FRAC_PI_2)));
        fit.put(Cylinder::new(0.017, 0.012), &look.spring, Transform::from_translation(cell(0.092, 0.0) + Vec3::X * 0.033).with_rotation(Quat::from_rotation_z(FRAC_PI_2)));
    } else {
        for (z, cap) in [(-0.05, &look.strap), (0.05, &look.steel)] {
            fit.put(Cylinder::new(0.01, 0.012), cap, Transform::from_translation(cell(0.099, z)));
        }
        fit.block([0.01, 0.026, 0.03], &look.alloy, cell(0.066, 0.006) + Vec3::X * 0.036);
    }
    fit.block([0.004, tall + 0.012, 0.022], &look.strap, cell(tall * 0.5, if big { 0.052 } else { 0.006 }) + Vec3::X * 0.035);
    // Its lead, back along the rail to the drive.
    fit.tube(cell(0.1, 0.05), at(0.09, 0.1, 0.23), 0.005, &look.strap);
    // The box on the left came off something else. It has its own hinges and
    // odd bolts, louvres for the charger, and the socket a crank pack plugs
    // into (`people::socket`).
    let door = |y: f32, z: f32| at(-out - 0.001, 0.014 + y, middle + z);
    fit.block([0.08, 0.008, long], &look.frame, at(-out + 0.04, 0.014, middle));
    fit.block([0.06, 0.098, long - 0.02], &look.cream, at(-out + 0.031, 0.067, middle));
    for z in [-0.06, 0.06] {
        fit.block([0.01, 0.012, 0.03], &look.steel, door(0.094, z));
        fit.block([0.008, 0.009, 0.009], &look.alloy, door(0.016, z));
    }
    for k in 0..3 {
        fit.block([0.006, 0.005, 0.04], &look.rubber, door(0.06 + k as f32 * 0.011, 0.042));
    }
    let across = Quat::from_rotation_z(FRAC_PI_2);
    let socket = tango_core::people::socket(spec);
    fit.put(Cylinder::new(0.019, 0.014), &look.spring, Transform::from_translation(socket).with_rotation(across));
    fit.put(Cylinder::new(0.012, 0.018), &look.rubber, Transform::from_translation(socket).with_rotation(across));
    // Across the tail, under the deck: the drive's finned case, its vent
    // facing out (`heat_view.rs`).
    let y = h.y + VENT.y;
    fit.block([0.114, 0.078, 0.02], &look.alloy, at(VENT.x, y, back - 0.007));
    // Down from it to the shaft that runs forward under the keel.
    fit.block([0.05, 0.07, 0.04], &look.case, at(0.018, 0.036, back - 0.045));
    let shaft = |z: f32| at(0.0, SHAFT - 0.004, z);
    fit.tube(shaft(back - 0.05), shaft(spec.wheels[2].attach.z - o.z + 0.02), 0.008, &look.alloy);
    // The steering servo, hung off the front bearer with its label still on.
    let axle = front_axle(spec) - o.z;
    // With both pairs driven one runs on under the keel to the front, in the
    // depot's orange, with a yellow joint at either end.
    if spec.all_driven() {
        let (fore, aft) = (axle + 0.05, spec.wheels[2].attach.z - o.z - 0.03);
        fit.tube(shaft(fore), shaft(aft), 0.011, &look.strap);
        for z in [fore + 0.012, aft - 0.012] {
            fit.block([0.03, 0.03, 0.026], &look.spring, shaft(z));
        }
    }
    // Another motor hangs under the tail: a red one finned all round, on
    // leads as thick as a finger, or a fat green drum with its wire on it.
    let plain = Build::default().motor.free;
    let can = at(0.0, 0.016, back - 0.002);
    let lying = |out: f32| Transform::from_translation(can + Vec3::X * out).with_rotation(across);
    if spec.build.motor.free > plain {
        fit.put(Cylinder::new(0.044, 0.15), &look.hot, lying(0.0));
        for k in 0..7 {
            fit.put(Cylinder::new(0.051, 0.006), &look.alloy, lying((k as f32 - 3.0) * 0.021));
        }
        for (x, lead) in [(0.03, &look.hot), (0.05, &look.rubber)] {
            fit.tube(can + Vec3::new(x + 0.03, 0.035, 0.0), at(0.105, 0.1, back - 0.01), 0.008, lead);
        }
    } else if spec.build.motor.free < plain {
        fit.put(Cylinder::new(0.042, 0.17), &look.winch, lying(0.0));
        for sx in [-1.0, 1.0] {
            fit.put(Cylinder::new(0.054, 0.012), &look.winch, lying(sx * 0.086));
            fit.put(Cylinder::new(0.016, 0.016), &look.alloy, lying(sx * 0.09));
        }
        for k in 0..9 {
            fit.put(Torus { major_radius: 0.044, minor_radius: 0.0055 }, &look.alloy, lying((k as f32 - 4.0) * 0.012));
        }
    }
    fit.block([0.07, 0.034, 0.04], &look.rubber, at(0.0, 0.052, axle + STEER_ARM + 0.032));
    fit.block([0.04, 0.016, 0.002], &look.spring, at(0.0, 0.054, axle + STEER_ARM + 0.053));

    let bar = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let rod = meshes.add(Cylinder::new(0.5, 1.0));
    for (i, w) in spec.wheels.iter().enumerate() {
        corner(commands, root, i, w.steers, spec.build.springs.strut > Build::default().springs.strut, look, &bar, &rod);
    }
    for pair in [0, 2] {
        if spec.wheels[pair].driven {
            differential(commands, meshes, root, spec, pair, look, &rod);
        }
    }
    if let Some(wheel) = spec.wheels.iter().position(|w| w.steers) {
        let link = Link { wheel, piece: Piece::Rack, girth: Vec2::new(0.012, 0.012) };
        commands.spawn((ChildOf(root), Mesh3d(bar), MeshMaterial3d(look.steel.clone()), Transform::IDENTITY, link));
    }
}

/// The finned case between one pair of wheels and the shafts out to them. The
/// front one is only there if it was fitted, and is still the depot's orange.
#[allow(clippy::too_many_arguments)]
fn differential(commands: &mut Commands, meshes: &mut Assets<Mesh>, root: Entity, spec: &RoverSpec, pair: usize, look: &Look, rod: &Handle<Mesh>) {
    let (b, z) = (floor(spec), spec.wheels[pair].attach.z);
    let across = Quat::from_rotation_z(FRAC_PI_2);
    let (case, shaft) = if pair == 0 { (&look.strap, &look.strap) } else { (&look.case, &look.alloy) };
    let mut fit = Fitter { commands, meshes, root };
    let middle = Vec3::new(0.0, b + SHAFT, z);
    fit.put(Cylinder::new(0.031, 0.06), case, Transform::from_translation(middle).with_rotation(across));
    fit.put(Cylinder::new(0.016, DIFF_X * 2.0), &look.steel, Transform::from_translation(middle).with_rotation(across));
    for x in [-0.024, -0.008, 0.008, 0.024] {
        fit.put(Cylinder::new(0.035, 0.004), &look.alloy, Transform::from_translation(middle + Vec3::X * x).with_rotation(across));
    }
    // Its snout, towards the shaft, and the filler plug.
    fit.put(Cylinder::new(0.016, 0.05), case, Transform::from_translation(middle + Vec3::Z * 0.035).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
    fit.block([0.012, 0.008, 0.012], &look.spring, middle + Vec3::Y * 0.035);
    for wheel in [pair, pair + 1] {
        for (piece, material, wide) in [(Piece::Shaft, shaft, 0.014), (Piece::Boot, &look.rubber, 0.028)] {
            commands.spawn((ChildOf(root), Mesh3d(rod.clone()), MeshMaterial3d(material.clone()), Transform::IDENTITY, Link { wheel, piece, girth: Vec2::splat(wide) }));
        }
    }
}

/// The links that hold one wheel. `sync` lays them where they belong.
#[allow(clippy::too_many_arguments)]
fn corner(commands: &mut Commands, root: Entity, i: usize, steers: bool, long: bool, look: &Look, bar: &Handle<Mesh>, rod: &Handle<Mesh>) {
    let mut link = |wheel: usize, piece: Piece, mesh: &Handle<Mesh>, material: &Handle<StandardMaterial>, girth: Vec2| {
        commands.spawn((ChildOf(root), Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), Transform::IDENTITY, Link { wheel, piece, girth }));
    };
    {
        link(i, Piece::Tower, bar, &look.steel, Vec2::new(0.012, 0.1));
        for leg in [-1.0, 1.0] {
            link(i, Piece::Lower(leg), bar, &look.frame, Vec2::new(0.016, 0.014));
        }
        link(i, Piece::Upper, bar, &look.frame, Vec2::new(0.014, 0.02));
        link(i, Piece::Damper, rod, &look.steel, Vec2::splat(0.012));
        for k in 0..COILS {
            link(i, Piece::Coil(k), rod, if long { &look.strap } else { &look.spring }, Vec2::splat(if long { 0.042 } else { 0.034 }));
        }
        link(i, Piece::Hose, rod, &look.rubber, Vec2::splat(0.007));
        if steers {
            link(i, Piece::TieRod, rod, &look.steel, Vec2::splat(0.008));
        }
    }
}

/// What turns with a wheel but does not roll: the carrier the wishbones
/// hold, the brake's back plate and, on a steered wheel, its arm.
pub fn carrier(commands: &mut Commands, meshes: &mut Assets<Mesh>, wheel: Entity, sx: f32, steers: bool, look: &Look) {
    let side = Quat::from_rotation_z(FRAC_PI_2);
    let mut fit = Fitter { commands, meshes, root: wheel };
    fit.put(Cylinder::new(0.046, 0.008), &look.steel, Transform::from_xyz(-sx * 0.054, 0.0, 0.0).with_rotation(side));
    fit.put(Cylinder::new(0.03, 0.014), &look.frame, Transform::from_xyz(-sx * 0.06, 0.0, 0.0).with_rotation(side));
    fit.block([0.012, 0.082, 0.03], &look.steel, Vec3::new(-sx * CARRIER, 0.003, 0.0));
    if steers {
        fit.block([0.012, 0.012, STEER_ARM + 0.008], &look.steel, Vec3::new(-sx * CARRIER, 0.0, STEER_ARM * 0.5));
    }
}

/// The mudguard over one tyre, and the flap behind it. It hangs on the
/// carrier, so it goes up and down and round with the wheel.
pub fn mudguard(commands: &mut Commands, meshes: &mut Assets<Mesh>, wheel: Entity, spec: &RoverSpec, sx: f32, look: &Look) {
    let (r, half) = (spec.wheel_radius + 0.021, spec.tyre_half() + 0.008);
    let mut fit = Fitter { commands, meshes, root: wheel };
    const FROM: f32 = -1.05;
    const TO: f32 = 1.35;
    fit.put(guard(r, half, FROM, TO), &look.paint, Transform::IDENTITY);
    let tip = |a: f32, r: f32| Vec3::new(0.0, a.cos() * r, a.sin() * r);
    let flap = Transform::from_translation(tip(TO, r - 0.002) + Vec3::new(0.0, -0.022, 0.004)).with_rotation(Quat::from_rotation_x(-0.12));
    fit.put(Cuboid::new(half * 1.75, 0.052, 0.004), &look.rubber, flap);
    // Two stays from the hub, on the inside where the tyre leaves room.
    for a in [-0.5, 0.75] {
        fit.tube(Vec3::new(-sx * (half + 0.002), 0.0, 0.0), tip(a, r - 0.006) - Vec3::X * sx * (half - 0.004), 0.004, &look.steel);
    }
}

/// A strip of pressed tin bent round the axle (x) from one angle to another,
/// both measured from straight up towards the tail.
fn guard(r: f32, half: f32, from: f32, to: f32) -> Mesh {
    // Across it: a crown with a rolled edge, outside and then back inside.
    let outer = [(-1.0, -0.017), (-0.97, -0.007), (-0.8, 0.0), (-0.4, 0.004), (0.0, 0.005), (0.4, 0.004), (0.8, 0.0), (0.97, -0.007), (1.0, -0.017)];
    let across: Vec<(f32, f32)> = outer.into_iter().chain(outer.into_iter().rev().map(|(x, y)| (x * 0.95, y - 0.004))).collect();
    const N: usize = 22;
    let row = across.len() as u32;
    let (mut points, mut indices) = (Vec::new(), Vec::new());
    for i in 0..=N {
        let t = i as f32 / N as f32;
        let (sin, cos) = (from + (to - from) * t).sin_cos();
        // Narrower and rounder towards either end.
        let end = 1.0 - (2.0 * t - 1.0).powi(8) * 0.14;
        for &(x, y) in &across {
            points.push([x * half * end, (r + y) * cos, (r + y) * sin]);
        }
        if i > 0 {
            for j in 0..row {
                let (a, b) = ((i as u32 - 1) * row + j, (i as u32 - 1) * row + (j + 1) % row);
                let (c, d) = (a + row, b + row);
                indices.extend([a, c, b, b, c, d]);
            }
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
        .with_inserted_indices(Indices::U32(indices))
        .with_computed_smooth_normals()
}

/// A box with every edge and corner rounded to `r`.
pub fn loaf(half: Vec3, r: f32) -> Mesh {
    let r = r.min(half.min_element());
    const BEND: usize = 7;
    let (mut points, mut normals, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    // Along each axis: close together round the bends, and nothing between.
    let steps = |h: f32| -> Vec<f32> {
        let bend = |k: usize| (h - r) + r * (k as f32 / BEND as f32 * std::f32::consts::FRAC_PI_4).tan();
        (0..=BEND).rev().map(|k| -bend(k)).chain((0..=BEND).map(bend)).collect()
    };
    for axis in 0..3 {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        let (us, vs) = (steps(half[u]), steps(half[v]));
        for side in [-1.0f32, 1.0] {
            let first = points.len() as u32;
            for &a in &us {
                for &b in &vs {
                    let mut q = Vec3::ZERO;
                    (q[axis], q[u], q[v]) = (side * half[axis], a, b);
                    let core = q.clamp(-(half - r), half - r);
                    let n = (q - core).normalize_or(Vec3::AXES[axis] * side);
                    points.push((core + n * r).to_array());
                    normals.push(n.to_array());
                }
            }
            let wide = vs.len() as u32;
            for i in 0..us.len() as u32 - 1 {
                for j in 0..wide - 1 {
                    let a = first + i * wide + j;
                    let (b, c, d) = (a + 1, a + wide, a + wide + 1);
                    if side > 0.0 { indices.extend([a, c, b, b, c, d]) } else { indices.extend([a, b, c, b, d, c]) }
                }
            }
        }
    }
    let uvs = vec![[0.0f32, 0.0]; points.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(indices))
}

/// The boards of the bed.
pub fn deck(commands: &mut Commands, meshes: &mut Assets<Mesh>, root: Entity, spec: &RoverSpec, look: &Look, planks: &[Handle<StandardMaterial>]) {
    let (h, o) = (spec.body_half, spec.body_offset);
    let mut fit = Fitter { commands, meshes, root };
    // From here on depths are below the underside of the planks.
    let at = |x: f32, down: f32, z: f32| Vec3::new(o.x + x, o.y + h.y - LID - down, o.z + z);
    let front = tub_front(spec);
    for sx in [-1.0, 1.0] {
        // What holds the boards up where they stand out past the tub, and a
        // strip along the ends of them, to lash to and to be scraped.
        fit.block([0.016, 0.018, h.z - front - 0.01], &look.frame, at(sx * (h.x - 0.022), 0.009, (front + h.z) * 0.5));
        fit.block([0.006, LID + 0.004, h.z - front], &look.steel, at(sx * (h.x - 0.003), -LID * 0.5, (front + h.z) * 0.5));
    }
    // Old, no two quite alike, with a gap to see the paint through.
    let count = ((h.z - front) / 0.07).round();
    let pitch = (h.z - front) / count;
    for k in 0..count as usize {
        let z = front + (k as f32 + 0.5) * pitch;
        let short = [0.0, 0.004, 0.0, 0.007, 0.002, 0.0, 0.005, 0.0][k % 8];
        let worn = (k % 3) as f32 * 0.0008;
        fit.block([h.x * 2.0 - 0.012 - short, LID - worn, pitch - 0.0085], &planks[k * 2 % planks.len()], at(0.0, -(LID - worn) * 0.5, z));
        for sx in [-1.0, 1.0] {
            fit.put(Cylinder::new(0.0065, LID + 0.002), &look.steel, Transform::from_translation(at(sx * (h.x - 0.022), -LID * 0.5, z)));
        }
    }
}

/// The nose: the forehead Chompy stands on, a grille between the lamps
/// (`rover_view.rs` has those), and a rubber bumper where the nose of the
/// body box is.
pub fn nose(commands: &mut Commands, meshes: &mut Assets<Mesh>, root: Entity, spec: &RoverSpec, look: &Look) {
    let (h, o) = (spec.body_half, spec.body_offset);
    let mut fit = Fitter { commands, meshes, root };
    let (top, belt, face) = (o.y + h.y - 0.002, o.y + BELT_Y, o.z - h.z);
    let long = BAY - 0.004;
    fit.put(loaf(Vec3::new(BELT, (top - belt) * 0.5, long * 0.5), 0.042), &look.cream, Transform::from_xyz(o.x, (top + belt) * 0.5, face + long * 0.5));
    // A dark mouth with a bright lip and three bars in it.
    let mouth = Vec3::new(o.x, belt - 0.03, face + 0.004);
    fit.put(loaf(Vec3::new(0.052, 0.016, 0.006), 0.0059), &look.alloy, Transform::from_translation(mouth));
    fit.put(loaf(Vec3::new(0.047, 0.0115, 0.006), 0.0059), &look.rubber, Transform::from_translation(mouth - Vec3::Z * 0.0025));
    for k in -1..=1 {
        fit.block([0.004, 0.02, 0.006], &look.alloy, mouth + Vec3::new(k as f32 * 0.023, 0.0, -0.007));
    }
    // Louvres for the radio, on each cheek.
    for sx in [-1.0, 1.0] {
        for k in 0..3 {
            fit.block([0.004, 0.006, 0.042], &look.rubber, Vec3::new(o.x + sx * (BELT - 0.0005), belt + 0.034 + k as f32 * 0.013, face + 0.082));
        }
    }
    // The bumper: a bar of old tyre on two brackets, and a tube under it.
    let [low, high] = bumper(spec);
    fit.put(loaf(Vec3::new(BUMPER, 0.016, 0.013), 0.0125), &look.rubber, Transform::from_translation(high));
    fit.tube(low - Vec3::X * (BUMPER - 0.02), low + Vec3::X * (BUMPER - 0.02), 0.0095, &look.steel);
    for sx in [-1.0, 1.0] {
        let leg = Vec3::X * sx * (BUMPER - 0.02);
        fit.put(Sphere::new(0.0095), &look.steel, Transform::from_translation(low + leg));
        fit.tube(low + leg, high + leg, 0.0085, &look.steel);
        fit.tube(high + leg * 0.8, high + leg * 0.8 + Vec3::Z * 0.05, 0.008, &look.steel);
    }
    // The radio's lead runs out to the camera on the right cheek.
    fit.tube(Vec3::new(o.x + 0.1, top - 0.03, face + 0.03), spec.lens() + Vec3::Z * 0.05, 0.005, &look.rubber);
}

/// The middle of the low tube and of the bar above it.
fn bumper(spec: &RoverSpec) -> [Vec3; 2] {
    let at = |y: f32| Vec3::new(spec.body_offset.x, floor(spec) + y, spec.body_offset.z - spec.body_half.z - 0.024);
    [at(0.01 - tango_core::cargo::LOOP), at(0.044)]
}

fn sync(play: Res<crate::Play>, mut links: Query<(&Link, &mut Transform)>) {
    let rover = &play.game.rover;
    for (link, mut at) in &mut links {
        let (a, b) = ends(rover, link);
        at.settle(between(a, b, link.girth));
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, sync.in_set(crate::Stage::Show));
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
        let (a, b) = ends(rover, &Link { wheel, piece, girth: Vec2::ONE });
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
                assert!((now - straight[i]).abs() < straight[i] * 0.15, "tie rod {i} at {steer}: {} -> {now}", straight[i]);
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

    /// One of everything in turn, on and off, two by two.
    #[test]
    fn a_turned_front_wheel_clears_the_bumper_and_the_tub() {
        for some in 0..1usize << tango_core::kit::PARTS.len() {
            turned_wheel_clears(built(some));
        }
    }

    #[test]
    fn a_loaf_is_as_big_as_it_is_asked_to_be_and_faces_outwards() {
        let half = Vec3::new(0.15, 0.04, 0.3);
        let mesh = loaf(half, 0.03);
        let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        let most = points.iter().fold(Vec3::ZERO, |m, p| m.max(Vec3::from(*p).abs()));
        assert!(most.abs_diff_eq(half, 1e-4), "{most}");
        let Some(Indices::U32(all)) = mesh.indices() else { panic!() };
        for t in all.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(points[i as usize]));
            let n = (b - a).cross(c - a);
            assert!(n.length() < 1e-9 || n.dot(a + b + c) > 0.0, "a face looks inwards at {a}");
        }
    }

    /// Everything that has its bit set is fitted.
    fn built(some: usize) -> Rover {
        let mut game = Game::in_world(World::bench(Surface::Asphalt, 0.0, 0.0).into(), Vec2::splat(1000.0), 0.0);
        let parts: Vec<_> = tango_core::kit::PARTS.iter().enumerate().filter(|(k, _)| some >> k & 1 == 1).map(|(_, p)| p).collect();
        game.rig(&parts);
        game.tick(&Controls::default(), 0.5);
        game.rover
    }

    fn turned_wheel_clears(mut rover: Rover) {
        let (lock, half) = (rover.spec.max_steer, rover.spec.tyre_half());
        for steer in [-lock, 0.0, lock] {
            for i in 0..2 {
                rover.wheels[i].steer = steer;
                let (at, sx) = (hub(&rover, i), rover.spec.wheels[i].attach.x.signum());
                let half_tub = |y: f32| if y > BELT_Y { BELT } else { WAIST };
                let mut near = Vec::new();
                for p in bumper(&rover.spec) {
                    near.extend((0..=20).map(|k| p + Vec3::X * sx * BUMPER * k as f32 / 20.0));
                }
                // And down the side of the tub, wherever the wheel might be.
                for k in 0..=12 {
                    let z = at.z - 0.18 + k as f32 * 0.03;
                    near.extend([-0.07, -0.04, 0.0, 0.03].map(|y| Vec3::new(sx * half_tub(y), y, z)).into_iter().filter(|p| p.z.abs() < rover.spec.body_half.z - 0.03));
                }
                for p in near {
                    // The point in the wheel's own frame: x along the axle.
                    let q = Quat::from_rotation_y(steer) * (p - at);
                    let inside = q.x.abs() < half + 0.002 && q.yz().length() < rover.spec.wheel_radius + 0.002;
                    assert!(!inside, "wheel {i} at {steer} rubs at {p}");
                }
            }
        }
    }
}
