// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The runabout under Chompy: a little flatbed in work-van teal and cream,
//! on four fat tyres that stand clear of it on arms of their own.
//!
//! Every size comes from the `RoverSpec`, or is measured off something that
//! does, so the machine on the screen is the one the physics has. A thing on
//! the bed stands on these boards and leans on these rails.

use super::crane::Casting;
use crate::rest::Settle;
use crate::scene::srgb;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use tango_core::cargo::{LOOP, RAIL_H, RAIL_T};
use tango_core::rover::{Rover, RoverSpec};
use tango_core::wagon::hook_local;

const TEAL: u32 = 0x1f7f7c;
const DEEP: u32 = 0x145a5c;
const CREAM: u32 = 0xf1e3c0;
const WORN: u32 = 0xc9b990;
const IRON: u32 = 0x343c40;
const DARK: u32 = 0x1b2023;
const RUBBER: u32 = 0x25272a;
const TREAD: u32 = 0x303338;
const STEEL: u32 = 0x9aa5a3;
const OAK: u32 = 0xa9794a;
const PINE: u32 = 0xbd8d5a;
const RUST: u32 = 0x8b4b2b;
const AMBER: u32 = 0xf39a1f;
const BRASS: u32 = 0xc99a4b;

/// How far a headlamp throws, m, and how bright it is.
const THROW: f32 = 42.0;
const LUMENS: f32 = 1_500_000.0;

/// What moves on it.
#[derive(Component)]
pub(super) enum Piece {
    Body,
    Wheel(usize),
    /// The arm a wheel swings on, from the body out to the hub.
    Link(usize),
    /// The spring over it.
    Coil(usize),
}

/// What lights up on it.
#[derive(Component, Clone, Copy, PartialEq)]
pub(super) enum Lamp {
    Head,
    Stop,
    Back,
}

#[derive(Component)]
pub(super) struct Throw;

/// A shape drawn from the side, nose to the right, and this wide.
fn slab(c: &mut Casting, rgb: u32, x: f32, wide: f32, side: &[[f32; 2]]) {
    c.prism(rgb, [x, 0.0, 0.0], Quat::from_rotation_y(FRAC_PI_2), wide, side);
}

fn chassis(spec: &RoverSpec) -> Casting {
    let mut c = Casting::default();
    let (w, h, l) = (spec.body_half * 1000.0).into();
    let (front, back) = spec.rack();
    let (front, back) = (front * 1000.0, back * 1000.0);
    let tuck = l * 0.7;

    // An iron keel, the painted tub over it and a cream band round the top.
    slab(&mut c, IRON, 0.0, w * 1.5, &[[-tuck, -h], [tuck, -h], [l * 0.93, -h * 0.35], [-l * 0.93, -h * 0.35]]);
    slab(&mut c, TEAL, 0.0, w * 2.0 - 10.0, &[[-tuck - 22.0, -h * 0.62], [tuck + 22.0, -h * 0.62], [l - 4.0, -h * 0.05], [l, h * 0.52], [-l, h * 0.52], [-l + 4.0, -h * 0.05]]);
    slab(&mut c, CREAM, 0.0, w * 2.0, &[[-l, h * 0.5], [l, h * 0.5], [l - 10.0, h - 7.0], [-l, h - 7.0]]);
    slab(&mut c, WORN, 0.0, w * 2.0 + 3.0, &[[-l - 1.0, h * 0.46], [l + 1.0, h * 0.46], [l + 1.0, h * 0.52], [-l - 1.0, h * 0.52]]);

    // The nose, where Chompy stands, is plate. The bed behind it is boards.
    c.case(DEEP, [0.0, h - 4.5, (front - l) * 0.5], [w * 2.0 - 16.0, 9.0, l + front - 10.0], 3.0);
    for x in [-1.0, 1.0] {
        for z in [-l + 24.0, front - 16.0] {
            c.boss(BRASS, [x * (w - 24.0), h, z], Vec3::Y, 6.0, 3.0);
        }
    }
    let boards = 6;
    let each = (w * 2.0 - RAIL_T * 2000.0) / boards as f32;
    for k in 0..boards {
        let x = (k as f32 + 0.5) * each - each * boards as f32 * 0.5;
        c.case(if k % 2 == 0 { OAK } else { PINE }, [x, h - 5.0, (front + back) * 0.5], [each - 3.0, 10.0, back - front - 8.0], 1.5);
        for z in [front + 34.0, back - 34.0] {
            c.boss(DARK, [x, h, z], Vec3::Y, 3.0, 1.4);
        }
    }

    // Rails round the bed: a tube on short posts, worn bright at the corners.
    let (t, high) = (RAIL_T * 1000.0, RAIL_H * 1000.0);
    let top = h + high - t * 0.5;
    let run = back - front;
    for s in [-1.0, 1.0] {
        let x = s * (w - t * 0.5);
        c.case(STEEL, [x, top, (front + back) * 0.5], [t, t, run], 4.0);
        c.case(TEAL, [x, h + high * 0.36, (front + back) * 0.5], [t * 0.5, high * 0.42, run - 12.0], 1.0);
        for k in 0..4 {
            c.case(IRON, [x, h + high * 0.4, front + t * 0.5 + (run - t) * k as f32 / 3.0], [t + 2.0, high * 0.86, t + 2.0], 3.0);
        }
    }
    for z in [front + t * 0.5, back - t * 0.5] {
        c.case(STEEL, [0.0, top, z], [w * 2.0, t, t], 4.0);
        c.case(TEAL, [0.0, h + high * 0.36, z], [w * 2.0 - 30.0, high * 0.42, t * 0.5], 1.0);
    }

    // Dark wells behind the wheels, with a lip, so that they have somewhere to go.
    let well = spec.wheel_radius * 1000.0 + 20.0;
    for (ws, hub) in spec.wheels.iter().zip([0, 1, 2, 3]) {
        let s = ws.attach.x.signum();
        let y = -(spec.strut - spec.mass * 9.81 / 4.0 / spec.spring) * 1000.0;
        let arch = |r: f32| std::array::from_fn::<[f32; 2], 11, _>(|k| {
            let a = PI * k as f32 / 10.0;
            [r * a.cos(), (y + r * a.sin()).min(h * 0.44)]
        });
        let z = ws.attach.z * 1000.0;
        for (rgb, r, out) in [(CREAM, well + 9.0, 0.0), (DARK, well, 2.0)] {
            c.prism(rgb, [s * (w - 6.0 + out), 0.0, z], Quat::from_rotation_y(FRAC_PI_2), 8.0, &arch(r));
        }
        // What each arm hangs on.
        let back = if hub < 2 { 1.0 } else { -1.0 };
        c.boss(STEEL, [s * (w - 4.0), pivot(spec, hub).y * 1000.0, z + back * 118.0], Vec3::X, 17.0, 34.0);
    }

    // Between the wheels: a step to stand on, a hatch with its catch, and vents.
    for s in [-1.0, 1.0] {
        c.case(OAK, [s * (w + 13.0), -h * 0.66, 0.0], [44.0, 10.0, 150.0], 2.0);
        for z in [-60.0, 60.0] {
            c.case(IRON, [s * (w + 2.0), -h * 0.74, z], [40.0, 10.0, 12.0], 2.0);
        }
        c.case(CREAM, [s * (w - 4.0), 6.0, 0.0], [6.0, 62.0, 84.0], 2.0);
        c.case(DEEP, [s * (w - 3.0), 6.0, 0.0], [6.0, 50.0, 72.0], 2.0);
        c.case(BRASS, [s * (w + 1.0), 6.0, 26.0], [4.0, 14.0, 6.0], 1.5);
        for k in 0..3 {
            c.case(DARK, [s * (w + 0.5), 20.0 - 12.0 * k as f32, -10.0], [2.0, 4.0, 40.0], 0.8);
        }
    }

    // The face: a grille with the lamps either side of it, over a bumper bar.
    c.case(DARK, [0.0, 8.0, -l - 1.0], [150.0, 62.0, 8.0], 2.0);
    for k in 0..4 {
        c.case(STEEL, [0.0, 30.0 - 15.0 * k as f32, -l - 6.0], [138.0, 5.0, 5.0], 1.5);
    }
    for s in [-1.0, 1.0] {
        c.boss(CREAM, [s * 122.0, 8.0, -l - 7.0], Vec3::Z, 43.0, 18.0);
        c.boss(STEEL, [s * 122.0, 8.0, -l - 15.0], Vec3::Z, 38.0, 6.0);
        c.case(IRON, [s * 122.0, h * 0.62, -l - 2.0], [34.0, 12.0, 10.0], 2.0);
        c.case(AMBER, [s * 122.0, h * 0.62, -l - 8.0], [26.0, 8.0, 6.0], 2.0);
        // Bump stops, and an iron out to each end of the bar.
        c.case(IRON, [s * 92.0, -h * 0.7, -l + 14.0], [18.0, 18.0, 60.0], 3.0);
        c.boss(RUBBER, [s * 92.0, -h * 0.8, -l - 26.0], Vec3::Z, 13.0, 8.0);
    }
    c.case(CREAM, [0.0, -h * 0.8, -l - 12.0], [w * 2.0 - 20.0, 30.0, 18.0], 6.0);
    // The loop under it, that catches what lies in the road.
    let hang = LOOP * 1000.0;
    c.case(STEEL, [0.0, -h - hang + 5.0, -l + 6.0], [w * 1.7, 9.0, 9.0], 3.0);
    for s in [-1.0, 1.0] {
        c.case(STEEL, [s * w * 0.84, -h - hang * 0.5 + 8.0, -l + 6.0], [9.0, hang + 24.0, 9.0], 3.0);
    }

    // The housing for the driver's lens stands off the right cheek.
    let eye = spec.lens() * 1000.0;
    c.case(IRON, [eye.x, eye.y - 4.0, (eye.z - l) * 0.5 + 8.0], [20.0, 16.0, -l - eye.z - 8.0], 3.0);
    c.case(DEEP, [eye.x, eye.y, eye.z + 24.0], [44.0, 38.0, 34.0], 8.0);
    c.boss(DARK, [eye.x, eye.y, eye.z + 5.0], Vec3::Z, 15.0, 6.0);

    // The tail: board, plate for the hook, and what is left of a sticker.
    c.case(DEEP, [0.0, 2.0, l + 1.0], [w * 1.1, 66.0, 6.0], 3.0);
    c.case(WORN, [-46.0, 12.0, l + 5.0], [54.0, 18.0, 2.0], 1.0);
    for s in [-1.0, 1.0] {
        c.case(IRON, [s * 148.0, 6.0, l + 2.0], [52.0, 60.0, 10.0], 3.0);
        c.boss(RUBBER, [s * 150.0, -h * 0.72, l + 4.0], Vec3::Z, 13.0, 14.0);
    }
    let hook = hook_local_of(spec) * 1000.0;
    c.case(IRON, [hook.x, (hook.y - h * 0.4) * 0.5, l + 4.0], [54.0, (hook.y + h * 0.4).abs() + 24.0, 10.0], 3.0);
    c.case(IRON, [hook.x, hook.y - 10.0, (l + hook.z) * 0.5 + 2.0], [26.0, 9.0, hook.z - l + 14.0], 2.0);
    c.boss(BRASS, [hook.x, hook.y, hook.z], Vec3::Y, 9.0, 24.0);

    // Where paint has met gatepost.
    for (x, y, z, long, tall) in [(1.0, 42.0, -300.0, 46.0, 7.0), (1.0, -30.0, 74.0, 30.0, 12.0), (-1.0, 50.0, 268.0, 60.0, 6.0), (-1.0, -34.0, -86.0, 22.0, 14.0), (-1.0, 88.0, -330.0, 34.0, 9.0)] {
        let out = if y > h * 0.5 { w } else { w - 5.0 };
        c.case(RUST, [x * out, y, z], [1.6, tall, long], 0.5);
    }
    c
}

/// Where the hook is for a rover of this build, without one to ask.
fn hook_local_of(spec: &RoverSpec) -> Vec3 {
    let bench = tango_core::world::World::bench(tango_core::world::Surface::Asphalt, 0.0, 0.0);
    hook_local(&Rover::parked(spec.clone(), &bench, Vec2::splat(100.0), 0.0))
}

fn wheel(spec: &RoverSpec, side: f32) -> Casting {
    let mut c = Casting::default();
    let (r, half) = (spec.wheel_radius * 1000.0, spec.tyre_half * 1000.0);
    // Round shoulders on a fat tyre, with lugs that run in from both edges.
    c.boss(RUBBER, [0.0; 3], Vec3::X, r - 7.0, half * 1.5);
    c.boss(RUBBER, [0.0; 3], Vec3::X, r - 22.0, half * 2.0);
    let lugs = 13;
    for k in 0..lugs * 2 {
        let a = TAU * k as f32 / (lugs * 2) as f32;
        let s = if k % 2 == 0 { 1.0 } else { -1.0 };
        let turn = Quat::from_rotation_x(a);
        let lug = |y: f32, z: f32| [[-half * 0.52, -y], [half * 0.52, -y], [half * 0.52, y], [-half * 0.52, y]].map(|[px, py]| [px, py * z]);
        let at = turn * Vec3::new(s * half * 0.44, r - 5.0, 0.0);
        c.prism(TREAD, at.to_array(), turn * Quat::from_rotation_y(s * 0.3), 15.0, &lug(5.0, 1.0));
        let shoulder = turn * Vec3::new(s * half * 0.9, r - 17.0, 0.0);
        c.prism(TREAD, shoulder.to_array(), turn * Quat::from_rotation_z(s * -0.85), 13.0, &lug(4.0, 1.0).map(|[x, y]| [x * 0.5, y]));
    }
    // A cream rim dished inside it, and a teal cap over the hub.
    let out = |x: f32| [side * x, 0.0, 0.0];
    c.boss(CREAM, out(half - 5.0), Vec3::X, r * 0.60, 14.0);
    c.boss(DARK, out(half - 1.5), Vec3::X, r * 0.48, 9.0);
    for k in 0..5 {
        let turn = Quat::from_rotation_x(TAU * k as f32 / 5.0);
        let at = turn * Vec3::new(side * (half + 1.0), r * 0.30, 0.0);
        c.prism(CREAM, at.to_array(), turn, 20.0, &[[-5.0, -r * 0.2], [5.0, -r * 0.2], [5.0, r * 0.2], [-5.0, r * 0.2]]);
        let nut = turn * Vec3::new(side * (half + 7.0), r * 0.24, 0.0);
        c.boss(STEEL, nut.to_array(), Vec3::X, 4.0, 4.0);
    }
    c.boss(TEAL, out(half + 3.0), Vec3::X, r * 0.17, 16.0);
    c.boss(IRON, out(-half + 4.0), Vec3::X, r * 0.5, 14.0);
    c
}

/// Where a wheel's arm is hung on the body.
fn pivot(spec: &RoverSpec, i: usize) -> Vec3 {
    let at = spec.wheels[i].attach;
    let back = if i < 2 { 0.118 } else { -0.118 };
    Vec3::new(at.x.signum() * (spec.body_half.x + 0.004), -spec.body_half.y * 0.45, at.z + back)
}

/// From `a` to `b`, for something a metre long made to stretch down its -Z.
fn between(a: Vec3, b: Vec3) -> Transform {
    let to = b - a;
    Transform::from_translation(a).with_rotation(Quat::from_rotation_arc(Vec3::NEG_Z, to.normalize_or(Vec3::NEG_Z))).with_scale(Vec3::new(1.0, 1.0, to.length()))
}

impl Piece {
    /// Where it is, in the rover's own frame.
    pub(super) fn pose(&self, r: &Rover) -> Transform {
        let spec = &r.spec;
        let hub = |i: usize| {
            // Up against the stop, the tyre has gone as far as it can.
            let mut at = r.hub_local(i);
            at.y = at.y.min(spec.wheels[i].attach.y);
            at
        };
        let inside = |i: usize| hub(i) - Vec3::X * spec.wheels[i].attach.x.signum() * (spec.tyre_half + 0.006);
        match *self {
            Piece::Body => Transform::from_translation(spec.body_offset),
            Piece::Wheel(i) => {
                let w = &r.wheels[i];
                Transform::from_translation(hub(i)).with_rotation(Quat::from_rotation_y(-w.steer) * Quat::from_rotation_x(-w.angle))
            }
            Piece::Link(i) => between(pivot(spec, i), inside(i)),
            Piece::Coil(i) => {
                let at = spec.wheels[i].attach;
                between(Vec3::new(at.x.signum() * (spec.body_half.x + 0.006), spec.body_half.y * 0.36, at.z), inside(i))
            }
        }
    }
}

pub(super) fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, spec: &RoverSpec) {
    let paint = materials.add(StandardMaterial { perceptual_roughness: 0.62, metallic: 0.05, ..default() });
    let mut add = |casting: Casting, piece: Piece| {
        commands.spawn((Mesh3d(meshes.add(casting.mesh())), MeshMaterial3d(paint.clone()), Transform::IDENTITY, piece, ChildOf(root)));
    };
    add(chassis(spec), Piece::Body);
    for (i, ws) in spec.wheels.iter().enumerate() {
        add(wheel(spec, ws.attach.x.signum()), Piece::Wheel(i));
        // Both of these are a metre long, to be drawn as long as they are.
        let mut link = Casting::default();
        link.case(IRON, [0.0, 0.0, -500.0], [20.0, 26.0, 1000.0], 5.0);
        add(link, Piece::Link(i));
        let mut coil = Casting::default();
        coil.case(STEEL, [0.0, 0.0, -500.0], [9.0, 9.0, 1000.0], 2.0);
        for k in 0..7 {
            coil.boss(AMBER, [0.0, 0.0, -150.0 - 110.0 * k as f32], Vec3::Z, 15.0, 48.0);
        }
        add(coil, Piece::Coil(i));
    }

    let mut lamp = |colour: u32, lamp: Lamp, mesh: Mesh, at: Vec3| {
        let glass = materials.add(StandardMaterial { base_color: srgb(colour), perceptual_roughness: 0.25, ..default() });
        commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(glass), Transform::from_translation(at), lamp, NotShadowCaster, ChildOf(root)));
    };
    let l = spec.body_half.z;
    let disc = |r: f32| Mesh::from(Cylinder::new(r, 0.006)).rotated_by(Quat::from_rotation_x(FRAC_PI_2));
    let block = |x: f32, y: f32| Mesh::from(Cuboid::new(x, y, 0.006));
    for s in [-1.0, 1.0] {
        lamp(0xfff3d2, Lamp::Head, disc(0.033), Vec3::new(s * 0.122, 0.008, -l - 0.019));
        lamp(0xb3241a, Lamp::Stop, block(0.040, 0.026), Vec3::new(s * 0.148, 0.018, l + 0.009));
        lamp(0xe9e6da, Lamp::Back, block(0.040, 0.014), Vec3::new(s * 0.148, -0.008, l + 0.009));
    }
    // Toed out a little and dipped, to light the verges as well as the road.
    // One of them throws shadows of what is in the way; two would cost twice.
    for s in [-1.0, 1.0] {
        commands.spawn((
            Throw,
            SpotLight { color: Color::srgb(1.0, 0.9, 0.72), intensity: 0.0, range: THROW, inner_angle: 0.16, outer_angle: 0.55, shadows_enabled: s > 0.0, ..default() },
            Transform::from_xyz(s * 0.122, 0.008, -l - 0.04).looking_to(Vec3::new(s * 0.07, -0.10, -1.0), Vec3::Y),
            ChildOf(root),
        ));
    }
}

pub(super) fn shine(
    play: Res<crate::Play>,
    lamps: Query<(&Lamp, &MeshMaterial3d<StandardMaterial>)>,
    mut throws: Query<&mut SpotLight, With<Throw>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let game = &play.game;
    let (head, back) = game.rover.lamps(game.light());
    for (lamp, handle) in &lamps {
        let glow = match lamp {
            Lamp::Head if head => LinearRgba::rgb(9.0, 7.6, 5.0),
            Lamp::Stop if game.rover.braking => LinearRgba::rgb(7.0, 0.25, 0.1),
            Lamp::Stop if head => LinearRgba::rgb(1.3, 0.05, 0.02),
            Lamp::Back if back => LinearRgba::rgb(4.0, 3.9, 3.5),
            _ => LinearRgba::BLACK,
        };
        if materials.get(&handle.0).is_some_and(|m| m.emissive != glow)
            && let Some(m) = materials.get_mut(&handle.0)
        {
            m.emissive = glow;
        }
    }
    let lumens = if head { LUMENS } else { 0.0 };
    for mut light in &mut throws {
        if light.intensity != lumens {
            light.intensity = lumens;
        }
    }
}

pub(super) fn sync(play: Res<crate::Play>, mut pieces: Query<(&mut Transform, &Piece)>) {
    for (mut at, piece) in &mut pieces {
        at.settle(piece.pose(&play.game.rover));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tango_core::world::{Surface, World as Island};

    #[test]
    fn the_wheels_drawn_stand_on_the_road_and_the_arms_reach_them() {
        let island = Island::bench(Surface::Asphalt, 0.0, 0.0);
        let mut game = tango_core::game::Game::in_world(island.into(), Vec2::splat(1000.0), 0.0);
        for _ in 0..90 {
            game.tick(&Default::default(), 1.0 / 60.0);
        }
        let r = &game.rover;
        for i in 0..4 {
            let hub = r.pos + r.rot * Piece::Wheel(i).pose(r).translation;
            let road = game.world.height(hub.x, hub.z);
            assert!((hub.y - road - r.spec.wheel_radius).abs() < 0.01, "wheel {i} is {} off", hub.y - road);
            let link = Piece::Link(i).pose(r);
            let end = link.transform_point(Vec3::NEG_Z);
            assert!(end.distance(Piece::Wheel(i).pose(r).translation) < r.spec.tyre_half + 0.02);
        }
    }

    #[test]
    fn nothing_of_the_body_hangs_below_what_the_physics_knows() {
        let spec = RoverSpec::runabout();
        let mesh = chassis(&spec).mesh();
        let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        let low = points.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        let high = points.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        assert!(low > -spec.body_half.y - LOOP - 0.03, "down to {low}");
        assert!((high - spec.body_half.y - RAIL_H).abs() < 0.005, "the rails come up to {high}");
    }
}
