// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The frame the rover is built on and the machine hung in it, laid out so
//! that it could work. It is a ladder: two pairs of rails, one over the other,
//! braced like a bridge, and open so that you can see right through it. The
//! upper pair is drilled its whole length and its ends are open sockets with a
//! pin through them, so another length can be let in, or anything bolted on.
//! A slatted deck lies across it for whatever Chompy picks up.
//!
//! Down between the rails is the weight: the motor controllers in their keel,
//! the battery strapped in on the right where it is easy to swap, and the box
//! with the charge socket on the left. The motor's finned case is bolted
//! across the tail where it gets the air, and turns a shaft to a differential
//! between the back wheels, with two half-shafts in rubber boots out from it.
//!
//! The nose is a round pressed cowl with two lamps in it, and Chompy's foot
//! goes down through it to the frame. A tube bumper takes the knocks.
//!
//! At each corner a pair of wishbones runs out to the hub with a
//! laid-down spring between them, and the front pair are turned by a servo
//! through a rack and two tie rods. Every link is put between its two ends
//! from the same wheel travel and steering the physics has, so a spring
//! closes up under a load and the rack runs across as the wheels turn. The
//! bumper, deck and tail stand where the body box of the physics does.

use crate::rest::Settle;
use crate::scene::srgb;
use bevy::prelude::*;
use std::f32::consts::FRAC_PI_2;
use tango_core::rover::{Frame, Rover, RoverSpec};

/// How far up the body box the upper rails and the cowl start: the wheels,
/// the drive and the steering work below this.
pub const DECK: f32 = 0.135;
/// How thick the deck is, at the top of the body box.
pub const LID: f32 = 0.02;
/// How much of the nose is under the cowl, ahead of the deck.
pub const BAY: f32 = 0.135;
/// Where the drive's case breathes, from the middle of the tail, m.
pub const VENT: Vec3 = Vec3::new(0.05, -0.022, 0.0);
/// The upper rails: how far out the middle of one is, how wide and how tall.
pub const UPPER: [f32; 3] = [0.122, 0.034, 0.052];
/// How far the open ends of them stand out behind the deck.
const SOCKET: f32 = 0.034;
/// The battery on the right and the socket's box on the left: where they
/// start and stop along the rover. They keep clear of a front wheel on full
/// lock.
pub const SLUNG: [f32; 2] = [-0.07, 0.1];
/// How far out they reach.
pub fn flank(spec: &RoverSpec) -> f32 {
    spec.body_half.x - 0.004
}
/// Half the width of the cowl over the nose.
pub fn cowl(spec: &RoverSpec) -> f32 {
    spec.body_half.x - 0.03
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
/// The nose guard's legs stand this far out at the top, and draw in to the
/// second at the frame, so a turned wheel clears them.
const GUARD: [f32; 2] = [0.17, 0.115];

pub struct Look {
    pub frame: Handle<StandardMaterial>,
    pub steel: Handle<StandardMaterial>,
    pub rubber: Handle<StandardMaterial>,
    pub spring: Handle<StandardMaterial>,
    pub strap: Handle<StandardMaterial>,
    /// Grey battery and drive cases, and the bare metal of their fins.
    pub case: Handle<StandardMaterial>,
    pub alloy: Handle<StandardMaterial>,
    /// The drilled rails.
    pub rail: Handle<StandardMaterial>,
    /// The windings of a strong motor.
    pub hot: Handle<StandardMaterial>,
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
            rail: paint(0xd9c9a0, 0.7, 0.1),
            hot: paint(0xb8382a, 0.45, 0.3),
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
    let (b, rail) = (floor(spec), RAIL);
    // From here on heights are above the skid plate.
    let at = |x: f32, y: f32, z: f32| Vec3::new(o.x + x, b + y, o.z + z);
    let mut fit = Fitter { commands, meshes, root };
    // The lower rails, and the plate that takes the rocks.
    for sx in [-1.0, 1.0] {
        fit.block([0.026, 0.034, h.z * 2.0 + 0.03], &look.frame, at(sx * rail, 0.018, 0.0));
    }
    fit.block([rail * 2.0 + 0.03, 0.006, h.z * 1.2], &look.steel, at(0.0, -0.003, 0.0));
    for z in [-(h.z - 0.035), h.z - 0.02] {
        fit.block([rail * 2.0 + 0.05, 0.03, 0.026], &look.frame, at(0.0, 0.055, z));
    }
    let back = h.z;
    // The keel between the rails, from the servo back to the drive: cables,
    // the charger and the motor controllers, shut in out of the wet.
    let longer = h.z - Frame::default().length * 0.5;
    fit.block([rail * 2.0 - 0.05, 0.07, 0.29 + longer], &look.case, at(0.0, 0.055, 0.045 + longer * 0.5));
    // Uprights between lower and upper, and braces from one to the next.
    let foot = |sx: f32, z: f32| at(sx * (rail + 0.004), 0.03, z);
    let head = |sx: f32, z: f32| at(sx * (UPPER[0] - 0.006), DECK + 0.02, z);
    let tail = h.z - 0.04;
    for sx in [-1.0, 1.0] {
        for (a, b) in [(-0.1, -0.1), (0.125, 0.125), (tail, tail), (-0.1, 0.012), (0.125, 0.012)] {
            fit.tube(foot(sx, a), head(sx, b), 0.0075, &look.frame);
        }
        // A longer pair has a bay let in at either end, braced and bolted, in
        // the orange it came in.
        if longer > 0.01 {
            for (a, b) in [(0.125, tail), (-0.1, 0.06 - h.z)] {
                fit.tube(foot(sx, a), head(sx, b), 0.0075, &look.strap);
            }
            for z in [0.02 + longer - h.z, h.z - longer - 0.03] {
                fit.block([UPPER[1] + 0.01, UPPER[2] + 0.008, 0.05], &look.strap, at(sx * UPPER[0], h.y * 2.0 - LID - UPPER[2] * 0.5, z));
            }
        }
    }
    // The battery, slung out on the right between the wheels: the same grey
    // case, yellow band and terminals as a loose one, and one strap to undo.
    let [fore, aft] = SLUNG;
    let (middle, long) = ((fore + aft) * 0.5, aft - fore);
    let out = flank(spec);
    let cell = |y: f32, z: f32| at(out - 0.034, 0.022 + y, middle + z);
    fit.block([0.09, 0.008, long], &look.frame, at(out - 0.045, 0.014, middle));
    fit.block([0.064, 0.088, long - 0.02], &look.case, cell(0.044, 0.0));
    fit.block([0.068, 0.022, long - 0.017], &look.spring, cell(0.042, 0.0));
    fit.block([0.067, 0.01, long - 0.016], &look.rubber, cell(0.09, 0.0));
    for (z, cap) in [(-0.05, &look.strap), (0.05, &look.steel)] {
        fit.put(Cylinder::new(0.01, 0.012), cap, Transform::from_translation(cell(0.099, z)));
    }
    fit.block([0.004, 0.1, 0.022], &look.strap, cell(0.044, 0.006) + Vec3::X * 0.035);
    fit.block([0.01, 0.026, 0.03], &look.alloy, cell(0.066, 0.006) + Vec3::X * 0.036);
    // Its lead, back along the rail to the drive.
    fit.tube(cell(0.1, 0.05), at(0.09, 0.1, 0.23), 0.005, &look.strap);
    // The box on the left came off something else. It has its own hinges and
    // odd bolts, louvres for the charger, and the socket a crank pack plugs
    // into (`people::socket`).
    let door = |y: f32, z: f32| at(-out - 0.001, 0.014 + y, middle + z);
    fit.block([0.08, 0.008, long], &look.frame, at(-out + 0.04, 0.014, middle));
    fit.block([0.06, 0.098, long - 0.02], &look.rail, at(-out + 0.031, 0.067, middle));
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
    fit.block([0.106, 0.07, 0.1], &look.case, at(VENT.x, y, back - 0.05));
    for k in 0..6 {
        fit.block([0.114, 0.078, 0.005], &look.alloy, at(VENT.x, y, back - 0.012 - k as f32 * 0.015));
    }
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
    // A bigger motor is a second can under the first, wound in red and finned
    // all round, on leads as thick as a finger.
    if spec.frame.pull > 1.0 {
        let can = at(0.0, 0.012, back - 0.005);
        fit.put(Cylinder::new(0.046, 0.15), &look.hot, Transform::from_translation(can).with_rotation(across));
        for k in 0..7 {
            fit.put(Cylinder::new(0.053, 0.006), &look.alloy, Transform::from_translation(can + Vec3::X * (k as f32 - 3.0) * 0.021).with_rotation(across));
        }
        for (x, lead) in [(0.03, &look.hot), (0.05, &look.rubber)] {
            fit.tube(can + Vec3::new(x + 0.03, 0.035, -0.02), at(0.105, 0.12, 0.1), 0.008, lead);
        }
    }
    fit.block([0.07, 0.034, 0.04], &look.rubber, at(0.0, 0.052, axle + STEER_ARM + 0.032));
    fit.block([0.04, 0.016, 0.002], &look.spring, at(0.0, 0.054, axle + STEER_ARM + 0.053));

    let bar = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let rod = meshes.add(Cylinder::new(0.5, 1.0));
    for (i, w) in spec.wheels.iter().enumerate() {
        corner(commands, root, i, w.steers, look, &bar, &rod);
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
fn corner(commands: &mut Commands, root: Entity, i: usize, steers: bool, look: &Look, bar: &Handle<Mesh>, rod: &Handle<Mesh>) {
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
            link(i, Piece::Coil(k), rod, &look.spring, Vec2::splat(0.034));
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

/// The upper rails and the deck across them.
#[allow(clippy::too_many_arguments)]
pub fn deck(commands: &mut Commands, meshes: &mut Assets<Mesh>, root: Entity, spec: &RoverSpec, look: &Look, planks: &[Handle<StandardMaterial>]) {
    let (h, o) = (spec.body_half, spec.body_offset);
    let mut fit = Fitter { commands, meshes, root };
    let [out, wide, tall] = UPPER;
    // From here on depths are below the underside of the planks.
    let at = |x: f32, down: f32, z: f32| Vec3::new(o.x + x, o.y + h.y - LID - down, o.z + z);
    let (fore, aft) = (0.02 - h.z, h.z + SOCKET);
    let front = tub_front(spec);
    let side = Quat::from_rotation_z(FRAC_PI_2);
    for sx in [-1.0, 1.0] {
        let x = sx * out;
        fit.block([wide, tall, aft - fore], &look.rail, at(x, tall * 0.5, (fore + aft) * 0.5));
        // Holes, evenly all along it. A few have something in them.
        for k in 0..((h.z * 2.0 - 0.14) / 0.07).round() as usize + 1 {
            let hole = Transform::from_translation(at(x, tall * 0.5, h.z - 0.06 - k as f32 * 0.07)).with_rotation(side);
            fit.put(Cylinder::new(0.0125, wide + 0.002), &look.rubber, hole);
            if k == 2 || (k == 5 && sx > 0.0) {
                fit.put(Cylinder::new(0.0085, wide + 0.012), &look.alloy, hole);
            }
        }
        // The open end, the thicker collar round it and the pin through both.
        fit.block([wide + 0.008, tall + 0.006, 0.02], &look.frame, at(x, tall * 0.5, aft - 0.012));
        fit.block([wide - 0.008, tall - 0.01, 0.004], &look.rubber, at(x, tall * 0.5, aft - 0.001));
        fit.put(Cylinder::new(0.005, wide + 0.024), &look.alloy, Transform::from_translation(at(x, tall * 0.5, aft - 0.012)).with_rotation(side));
        // A strip along the ends of the planks, to lash to and to be scraped.
        fit.block([0.006, LID + 0.004, h.z - front], &look.steel, at(sx * (h.x - 0.003), -LID * 0.5, (front + h.z) * 0.5));
    }
    // Between the rails at the tail.
    fit.block([out * 2.0 - wide, 0.036, 0.02], &look.rail, at(0.0, 0.02, h.z - 0.014));
    // The planks: old, no two quite alike, with a gap to see the road through.
    let count = ((h.z - front) / 0.07).round();
    let pitch = (h.z - front) / count;
    for k in 0..count as usize {
        let z = front + (k as f32 + 0.5) * pitch;
        let short = [0.0, 0.004, 0.0, 0.007, 0.002, 0.0, 0.005, 0.0][k % 8];
        let worn = (k % 3) as f32 * 0.0008;
        fit.block([h.x * 2.0 - 0.012 - short, LID - worn, pitch - 0.0085], &planks[k * 2 % planks.len()], at(0.0, -(LID - worn) * 0.5, z));
        for sx in [-1.0, 1.0] {
            fit.put(Cylinder::new(0.0065, LID + 0.002), &look.steel, Transform::from_translation(at(sx * out, -LID * 0.5, z)));
        }
    }
}

/// The nose: a round pressed cowl with a cream band over it where Chompy
/// stands (the lamps in its face are `rover_view.rs`), and a tube bumper
/// round it where the nose of the body box is.
#[allow(clippy::too_many_arguments)]
pub fn bay(commands: &mut Commands, meshes: &mut Assets<Mesh>, root: Entity, spec: &RoverSpec, look: &Look, paint: &Handle<StandardMaterial>, band: &Handle<StandardMaterial>) {
    let (h, o) = (spec.body_half, spec.body_offset);
    let (top, under) = (o.y + h.y - 0.003, floor(spec) + DECK - 0.004);
    let cowl = cowl(spec);
    let mut fit = Fitter { commands, meshes, root };
    let across = Quat::from_rotation_z(FRAC_PI_2);
    let round = (top - under) * 0.5;
    let middle = under + round;
    let (fore, aft) = (o.z - h.z + round, o.z + tub_front(spec) - 0.006);
    // Rounded over at the front, and softer at each shoulder.
    for (half, r, material) in [(cowl - 0.02, round, paint), (0.062, round + 0.0025, band)] {
        fit.block([half * 2.0, r * 2.0, aft - fore], material, Vec3::new(o.x, middle, (fore + aft) * 0.5));
        fit.put(Cylinder::new(r, half * 2.0).mesh().resolution(28).build(), material, Transform::from_xyz(o.x, middle, fore).with_rotation(across));
    }
    for sx in [-1.0, 1.0] {
        let x = o.x + sx * (cowl - 0.02);
        fit.put(Sphere::new(round).mesh().uv(24, 14), paint, Transform::from_xyz(x, middle, fore).with_scale(Vec3::new(0.02 / round, 1.0, 1.0)));
        fit.block([0.02, round * 2.0 - 0.02, aft - fore], paint, Vec3::new(x + sx * 0.01, middle, (fore + aft) * 0.5));
        // Louvres for the radio.
        for k in 0..3 {
            fit.block([0.004, 0.007, 0.05], &look.rubber, Vec3::new(x + sx * 0.0195, middle - 0.014 + k as f32 * 0.014, aft - 0.036));
        }
    }
    // The slot it breathes through, between the lamps.
    for k in 0..2 {
        fit.block([0.074 - k as f32 * 0.018, 0.0055, 0.012], &look.rubber, Vec3::new(o.x, middle - 0.012 - k as f32 * 0.012, o.z - h.z + 0.003));
    }
    for sx in [-1.0, 1.0] {
        let [low, bend, head] = guard(spec, sx);
        let back = low + Vec3::new(0.0, 0.02, 0.06);
        for (a, b) in [(low, bend), (bend, head), (low, back)] {
            fit.tube(a, b, 0.0095, &look.steel);
        }
        for joint in [low, bend, head] {
            fit.put(Sphere::new(0.0105), &look.steel, Transform::from_translation(joint));
        }
    }
    let ([low, _, head], [low_left, _, head_left]) = (guard(spec, 1.0), guard(spec, -1.0));
    fit.tube(low_left, low, 0.0095, &look.steel);
    fit.tube(head_left, head, 0.0095, &look.steel);
    // The radio's lead runs out to the camera on the right cheek.
    fit.tube(Vec3::new(o.x + 0.1, top - 0.02, fore), spec.lens() + Vec3::Z * 0.05, 0.005, &look.rubber);
}

/// One side of the bumper: up from its lowest bar, which hangs a little below
/// the frame, and out towards the wheel.
fn guard(spec: &RoverSpec, sx: f32) -> [Vec3; 3] {
    let (h, o) = (spec.body_half, spec.body_offset);
    let nose = o.z - h.z - 0.024;
    let at = |x: f32, y: f32| Vec3::new(o.x + sx * x, floor(spec) + y, nose);
    let [head, foot] = GUARD;
    [at(foot, 0.01 - tango_core::cargo::LOOP), at(head - 0.01, 0.055), at(head, 0.105)]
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

    #[test]
    fn a_turned_front_wheel_clears_the_nose_guard() {
        for some in 0..1usize << tango_core::kit::PARTS.len() {
            turned_wheel_clears(built(some));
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
                let [low, bend, head] = guard(&rover.spec, sx);
                for (a, b) in [(low, bend), (bend, head)] {
                    for k in 0..=20 {
                        // The tube in the wheel's own frame: x along the axle.
                        let p = Quat::from_rotation_y(steer) * (a.lerp(b, k as f32 / 20.0) - at);
                        let inside = p.x.abs() < half + 0.0095 && p.yz().length() < rover.spec.wheel_radius + 0.0095;
                        assert!(!inside, "wheel {i} at {steer} rubs the guard at {p}");
                    }
                }
            }
        }
    }
}
