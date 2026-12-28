// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The machine under and around a cooler, laid out so that it could work.
//! Two frame rails carry everything. The heavy things hang low between the
//! wheels: a battery in a saddle on each side. The drive's case and the
//! tyre pump are bolted across the tail, where they get the air. Over all
//! that, on four legs, is a deck, and the cooler strapped to it is only the
//! box it carries: it stops short of the nose, and the bay left open in
//! front holds the mast the arm stands on, the pump's air tank and the
//! radio, inside a tube guard that takes the knocks.
//!
//! At each corner a pair of wishbones runs out to the hub motor with a
//! laid-down spring between them, and the front pair are turned by a servo
//! through a rack and two tie rods. Every link is put between its two ends
//! from the same wheel travel and steering the physics has, so a spring
//! closes up under a load and the rack runs across as the wheels turn; the
//! pump's flywheel spins while the tyres are being filled. Both coolers
//! are built on it, and the guard, deck and tail stand where the body box
//! of the physics does.

use crate::rest::Settle;
use crate::scene::srgb;
use bevy::prelude::*;
use std::f32::consts::FRAC_PI_2;
use tango_core::rover::{Rover, RoverSpec};

/// How much of the bottom of the body box is machinery. The tub sits on
/// top of this.
pub const DECK: f32 = 0.135;
/// Height of the lid, at the top of the body box.
pub const LID: f32 = 0.08;
/// How much of the nose is open bay, ahead of the tub.
pub const BAY: f32 = 0.135;
/// Where the drive's case breathes, from the middle of the tail, m.
pub const VENT: Vec3 = Vec3::new(0.05, -0.092, 0.0);

/// Rails run this far out from the middle.
const RAIL_X: f32 = 0.095;
/// Where the wishbones hinge on the frame.
const PIVOT_X: f32 = 0.112;
/// The hub carrier stands this far inboard of the middle of the tyre.
const CARRIER: f32 = 0.052;
/// The steering arm reaches this far back from the kingpin.
const STEER_ARM: f32 = 0.058;
const COILS: usize = 5;
/// The nose guard's legs stand this far out at the top, and draw in to the
/// second at the frame, so a turned wheel clears them.
const GUARD: [f32; 2] = [0.185, 0.115];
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
    /// The motor's lead, from the carrier up to the frame.
    Lead,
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

/// Where the tip of a front wheel's steering arm is.
fn steer_tip(rover: &Rover, i: usize) -> Vec3 {
    let sx = rover.spec.wheels[i].attach.x.signum();
    hub(rover, i) + Quat::from_rotation_y(-rover.wheels[i].steer) * Vec3::new(-sx * CARRIER, 0.0, STEER_ARM)
}

/// How far the servo has pushed the rack to one side.
fn rack_shift(rover: &Rover) -> f32 {
    let fronts = (0..4).filter(|&i| rover.spec.wheels[i].steers);
    let (mut sum, mut n) = (0.0, 0.0);
    for i in fronts {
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
    let hub = hub(rover, link.wheel);
    let carrier = Vec3::new(hub.x - sx * CARRIER, hub.y, hub.z);
    let lower = |leg: f32| (Vec3::new(sx * PIVOT_X, b + 0.016, w.z + leg * 0.034), carrier + Vec3::new(0.0, -0.022, leg * 0.012));
    match link.piece {
        Piece::Lower(leg) => lower(leg),
        Piece::Upper => (Vec3::new(sx * PIVOT_X, b + 0.056, w.z), carrier + Vec3::Y * 0.03),
        Piece::Tower => (Vec3::new(sx * (PIVOT_X + 0.004), b, w.z), Vec3::new(sx * (PIVOT_X + 0.004), b + 0.108, w.z)),
        Piece::Damper | Piece::Coil(_) => {
            let (inner, outer) = lower(e);
            let top = Vec3::new(sx * (PIVOT_X + 0.006), b + 0.1, w.z + e * 0.036);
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
        Piece::Lead => (carrier + Vec3::new(0.0, 0.036, -e * 0.012), Vec3::new(sx * (RAIL_X - 0.01), b + 0.068, w.z - e * 0.05)),
        Piece::TieRod => (Vec3::new(rack_shift(rover) + sx * 0.062, b + 0.05, front_axle(spec) + STEER_ARM + 0.004), steer_tip(rover, link.wheel)),
        Piece::Rack => {
            let at = Vec3::new(rack_shift(rover), b + 0.05, front_axle(spec) + STEER_ARM + 0.004);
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
    /// A flat bar from one point to another.
    fn bar(&mut self, a: Vec3, b: Vec3, girth: Vec2, material: &Handle<StandardMaterial>) {
        self.put(Cuboid::new(1.0, 1.0, 1.0), material, between(a, b, girth));
    }
    /// A round tube from one point to another.
    fn tube(&mut self, a: Vec3, b: Vec3, radius: f32, material: &Handle<StandardMaterial>) {
        self.put(Cylinder::new(radius, 1.0), material, between(a, b, Vec2::ONE));
    }
}

/// Build the frame and all it carries low down under `root`, and hang the
/// links for each wheel on it.
pub fn install(commands: &mut Commands, meshes: &mut Assets<Mesh>, root: Entity, rover: &Rover, bot: bool, look: &Look) {
    let spec = &rover.spec;
    let (h, o) = (spec.body_half, spec.body_offset);
    let b = floor(spec);
    let lie = Quat::from_rotation_x(FRAC_PI_2);
    // From here on heights are above the skid plate.
    let at = |x: f32, y: f32, z: f32| Vec3::new(o.x + x, b + y, o.z + z);
    let mut fit = Fitter { commands, meshes, root };
    // Two rails the length of the machine, and the plate that takes the rocks.
    for sx in [-1.0, 1.0] {
        fit.block([0.03, 0.04, h.z * 2.0 + 0.07], &look.frame, at(sx * RAIL_X, 0.02, 0.0));
    }
    fit.block([RAIL_X * 2.0 + 0.03, 0.006, h.z * 1.2], &look.steel, at(0.0, -0.003, 0.0));
    // Bearers across the rails. The middle pair run out to a side rail
    // between the wheels: something to lash to and to be kicked.
    for z in [-0.05, 0.05] {
        fit.block([0.5, 0.016, 0.026], &look.frame, at(0.0, 0.048, z));
    }
    for z in [-(h.z - 0.035), h.z - 0.02] {
        fit.block([RAIL_X * 2.0 + 0.05, 0.03, 0.026], &look.frame, at(0.0, 0.055, z));
    }
    let (front, back) = (tub_front(spec), h.z);
    for sx in [-1.0, 1.0] {
        fit.put(Cylinder::new(0.011, 0.13), &look.steel, Transform::from_translation(at(sx * 0.25, 0.048, 0.0)).with_rotation(lie));
        // The battery in its saddle on the bearers, outside the rail: the
        // same grey case, yellow band and terminals as a loose one.
        fit.block([0.09, 0.052, 0.12], &look.case, at(sx * 0.165, 0.083, 0.0));
        fit.block([0.093, 0.016, 0.123], &look.spring, at(sx * 0.165, 0.081, 0.0));
        fit.block([0.094, 0.01, 0.124], &look.rubber, at(sx * 0.165, 0.112, 0.0));
        for (z, cap) in [(-0.035, &look.strap), (0.035, &look.steel)] {
            fit.put(Cylinder::new(0.009, 0.01), cap, Transform::from_translation(at(sx * 0.192, 0.12, z)));
        }
        // Its lead, back along the rail to the drive.
        fit.tube(at(sx * 0.13, 0.1, 0.055), at(sx * 0.095, 0.1, 0.22), 0.005, &look.strap);
        // The deck's legs off the rails.
        for z in [front + 0.03, 0.15] {
            fit.block([0.02, DECK - 0.055, 0.02], &look.frame, at(sx * RAIL_X, 0.04 + (DECK - 0.055) * 0.5, z));
        }
        // A webbing strap, from the side rail up over the moulded grip.
        let top = Vec3::new(o.x + sx * (h.x + 0.02), o.y + 0.045, o.z);
        for z in [-0.055, 0.055] {
            fit.bar(at(sx * 0.25, 0.055, z), top, Vec2::new(0.004, 0.016), &look.strap);
        }
        fit.block([0.012, 0.012, 0.05], &look.strap, top);
        // The ratchet, a third of the way up the front run.
        let foot = at(sx * 0.25, 0.055, -0.055);
        fit.bar(foot.lerp(top, 0.3), foot.lerp(top, 0.52), Vec2::new(0.012, 0.024), &look.steel);
        // A clip turned up at each corner of the tub.
        for z in [front - 0.003, back + 0.003] {
            fit.block([0.05, 0.04, 0.006], &look.steel, at(sx * (h.x - 0.035), DECK + 0.006, z));
        }
    }
    // The deck, narrower under the bay so that the front wheels can turn.
    fit.block([h.x * 2.0, 0.015, back - front], &look.frame, at(0.0, DECK - 0.0075, (front + back) * 0.5));
    fit.block([0.27, 0.012, BAY - 0.01], &look.frame, at(0.0, DECK - 0.0075, front - BAY * 0.5 + 0.005));
    // Across the tail, under the deck: the drive's finned case on the
    // right, its vent facing out (`heat_view.rs`), and the tyre pump on the
    // left. The tow post stands between them.
    let y = h.y + VENT.y;
    fit.block([0.106, 0.07, 0.1], &look.case, at(VENT.x, y, back - 0.05));
    for k in 0..6 {
        fit.block([0.114, 0.078, 0.005], &look.alloy, at(VENT.x, y, back - 0.012 - k as f32 * 0.015));
    }
    let pump = at(-0.066, y - 0.004, back);
    fit.put(Cylinder::new(0.028, 0.075), &look.case, Transform::from_translation(pump - Vec3::Z * 0.052).with_rotation(lie));
    fit.block([0.024, 0.03, 0.03], &look.alloy, pump + Vec3::new(0.0, 0.028, -0.045));
    fit.block([0.05, 0.012, 0.07], &look.frame, pump + Vec3::new(0.0, -0.032, -0.05));
    fit.block([0.016, 0.06, 0.012], &look.steel, at(0.0, 0.04, back + 0.035));
    // The steering servo, hung off the front bearer with its label still on.
    let axle = front_axle(spec) - o.z;
    fit.block([0.07, 0.034, 0.04], &look.rubber, at(0.0, 0.052, axle + STEER_ARM + 0.032));
    fit.block([0.04, 0.016, 0.002], &look.spring, at(0.0, 0.054, axle + STEER_ARM + 0.053));
    // The pump's flywheel, with one painted bar across it to show it turn.
    let wheel = fit.commands.spawn((ChildOf(root), Flywheel { bot }, Transform::from_translation(pump + Vec3::Z * 0.004), Visibility::Inherited)).id();
    fit.root = wheel;
    fit.put(Cylinder::new(0.036, 0.01), &look.steel, Transform::from_rotation(lie));
    fit.block([0.062, 0.012, 0.006], &look.spring, Vec3::Z * 0.006);
    fit.put(Cylinder::new(0.01, 0.018), &look.alloy, Transform::from_rotation(lie));

    let bar = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let rod = meshes.add(Cylinder::new(0.5, 1.0));
    let mut link = |wheel: usize, piece: Piece, mesh: &Handle<Mesh>, material: &Handle<StandardMaterial>, girth: Vec2| {
        let link = Link { wheel, bot, piece, girth };
        let (a, z) = ends(rover, &link);
        commands.spawn((ChildOf(root), Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), between(a, z, girth), link));
    };
    for (i, w) in spec.wheels.iter().enumerate() {
        link(i, Piece::Tower, &bar, &look.steel, Vec2::new(0.012, 0.1));
        for leg in [-1.0, 1.0] {
            link(i, Piece::Lower(leg), &bar, &look.frame, Vec2::new(0.016, 0.014));
        }
        link(i, Piece::Upper, &bar, &look.frame, Vec2::new(0.014, 0.02));
        link(i, Piece::Damper, &rod, &look.steel, Vec2::splat(0.012));
        for k in 0..COILS {
            link(i, Piece::Coil(k), &rod, &look.spring, Vec2::splat(0.034));
        }
        link(i, Piece::Lead, &rod, &look.rubber, Vec2::splat(0.007));
        if w.steers {
            link(i, Piece::TieRod, &rod, &look.steel, Vec2::splat(0.008));
        }
    }
    if let Some(i) = spec.wheels.iter().position(|w| w.steers) {
        link(i, Piece::Rack, &bar, &look.steel, Vec2::new(0.012, 0.012));
    }
}

/// What turns with a wheel but does not roll: the carrier the wishbones
/// hold, the motor's finned back plate and, on a steered wheel, its arm.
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

/// The box it carries: a shallow moulded tub, a lid and a dark seam between.
#[allow(clippy::too_many_arguments)]
pub fn tub(commands: &mut Commands, meshes: &mut Assets<Mesh>, root: Entity, spec: &RoverSpec, look: &Look, body: &Handle<StandardMaterial>, lid: &Handle<StandardMaterial>) {
    let (h, o) = (spec.body_half, spec.body_offset);
    let long = h.z - tub_front(spec);
    let at = |y: f32| o + Vec3::new(0.0, y, BAY * 0.5);
    let mut fit = Fitter { commands, meshes, root };
    fit.block([h.x * 2.0, h.y * 2.0 - LID - DECK, long], body, at((DECK - LID) * 0.5));
    fit.block([h.x * 2.0 + 0.02, LID, long + 0.02], lid, at(h.y - LID * 0.5));
    fit.block([h.x * 2.0 + 0.024, 0.012, long + 0.024], &look.steel, at(h.y - LID));
}

/// The open bay at the nose. A mast off the front bearer takes whatever
/// goes on top (an arm, a beacon) straight down into the frame, braced to
/// the deck. Round it a tube guard stands where the nose of the body box
/// is, and its crossbar and centre plate hold the camera and the screen.
pub fn bay(commands: &mut Commands, meshes: &mut Assets<Mesh>, root: Entity, spec: &RoverSpec, look: &Look) {
    let (h, o) = (spec.body_half, spec.body_offset);
    let (top, deck) = (o.y + h.y, floor(spec) + DECK);
    let nose = o.z - h.z + 0.009;
    let back = o.z + tub_front(spec) - 0.022;
    let mast = o.z - h.z + 0.06;
    let mut fit = Fitter { commands, meshes, root };
    // The mast, the plate where it passes the deck and the one it carries.
    let foot = floor(spec) + 0.07;
    fit.block([0.042, top + 0.02 - foot, 0.042], &look.frame, Vec3::new(o.x, (top + 0.02 + foot) * 0.5, mast));
    fit.block([0.09, 0.008, 0.07], &look.steel, Vec3::new(o.x, deck + 0.004, mast));
    fit.block([0.11, 0.012, 0.1], &look.steel, Vec3::new(o.x, top + 0.02, mast));
    for sx in [-1.0, 1.0] {
        fit.tube(Vec3::new(o.x + sx * 0.1, deck, back), Vec3::new(o.x + sx * 0.016, top - 0.02, mast), 0.008, &look.frame);
        let [low, bend, head] = guard(spec, sx);
        let rear = Vec3::new(head.x, head.y, back);
        for (a, b) in [(low, bend), (bend, head), (head, rear), (rear, Vec3::new(o.x + sx * 0.13, deck, back))] {
            fit.tube(a, b, 0.0085, &look.steel);
        }
        for joint in [bend, head, rear] {
            fit.put(Sphere::new(0.0095), &look.steel, Transform::from_translation(joint));
        }
        // Slats over each side of the bay, to stand a thing on.
        for k in 0..3 {
            fit.block([0.13, 0.006, 0.014], &look.frame, Vec3::new(o.x + sx * 0.12, top - 0.003, nose + 0.024 + k as f32 * 0.031));
        }
    }
    for (y, r) in [(top - 0.0085, 0.0085), (top - 0.105, 0.0075)] {
        fit.tube(Vec3::new(o.x - GUARD[0], y, nose), Vec3::new(o.x + GUARD[0], y, nose), r, &look.steel);
    }
    fit.block([0.1, 0.17, 0.006], &look.frame, Vec3::new(o.x, o.y - 0.005, o.z - h.z + 0.003));
    // The air tank for the tyres stands in two bands on the left.
    let tank = Vec3::new(o.x - 0.115, deck + 0.07, mast + 0.012);
    fit.put(Capsule3d::new(0.034, 0.066), &look.alloy, Transform::from_translation(tank));
    for y in [-0.022, 0.022] {
        fit.put(Cylinder::new(0.0355, 0.009), &look.strap, Transform::from_translation(tank + Vec3::Y * y));
    }
    fit.put(Cylinder::new(0.007, 0.024), &look.spring, Transform::from_translation(tank + Vec3::Y * 0.075));
    // The radio, in a box on the right with a lead to the camera.
    let radio = Vec3::new(o.x + 0.11, deck + 0.05, mast + 0.012);
    fit.block([0.07, 0.086, 0.066], &look.case, radio);
    fit.block([0.072, 0.01, 0.068], &look.spring, radio + Vec3::Y * 0.024);
    fit.tube(radio + Vec3::new(0.02, 0.04, -0.02), Vec3::new(o.x + h.x - 0.038, top - 0.105, nose), 0.005, &look.rubber);
}

/// One side of the nose guard: off the rail end, out over the wheel, and up.
fn guard(spec: &RoverSpec, sx: f32) -> [Vec3; 3] {
    let (h, o) = (spec.body_half, spec.body_offset);
    let nose = o.z - h.z + 0.009;
    let at = |x: f32, y: f32| Vec3::new(o.x + sx * x, y, nose);
    [at(GUARD[1], floor(spec) + 0.03), at(GUARD[0], floor(spec) + DECK + 0.045), at(GUARD[0], o.y + h.y - 0.0085)]
}

fn sync(play: Res<crate::Play>, mut links: Query<(&Link, &mut Transform)>) {
    for (link, mut at) in &mut links {
        let rover = if link.bot {
            let Some(bot) = &play.game.bot else { continue };
            &bot.rover
        } else {
            &play.game.rover
        };
        let (a, b) = ends(rover, link);
        at.settle(between(a, b, link.girth));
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
    app.add_systems(Update, (sync, pump).in_set(crate::Stage::Show));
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
        assert!(rack_shift(&rover).abs() < 1e-4);
        let mut shifts = Vec::new();
        for steer in [-0.6, 0.6] {
            for i in 0..2 {
                rover.wheels[i].steer = steer;
            }
            shifts.push(rack_shift(&rover));
            for i in 0..2 {
                let now = length(&rover, i, Piece::TieRod);
                assert!((now - straight[i]).abs() < straight[i] * 0.12, "tie rod {i} at {steer}: {} -> {now}", straight[i]);
            }
        }
        assert!(shifts[0] * shifts[1] < 0.0 && shifts[0].abs() > 0.02, "rack {shifts:?}");
    }

    #[test]
    fn the_running_gear_stays_under_the_tub_and_off_the_road() {
        let mut rover = parked();
        let deck = floor(&rover.spec) + DECK;
        let road = (0..4).map(|i| hub(&rover, i).y).fold(f32::MAX, f32::min) - rover.spec.wheel_radius;
        for bump in [0.0, 0.04] {
            for w in &mut rover.wheels {
                w.compression += bump;
            }
            for wheel in 0..4 {
                for piece in [Piece::Lower(-1.0), Piece::Lower(1.0), Piece::Upper, Piece::Tower, Piece::Damper, Piece::Lead] {
                    let (a, b) = span(&rover, wheel, piece);
                    for end in [a, b] {
                        // Inboard of the tyre it must be below the deck.
                        assert!(end.x.abs() > rover.spec.body_half.x - 0.005 || end.y <= deck - 0.015, "{wheel}: {end} is up in the tub");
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
