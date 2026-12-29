// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The depot: a round-roofed tin hut off the old airfield, lined with boards
//! by whoever has kept it since, and what there is to work with inside. The
//! works at Ramsfold is a bigger one of the same, for tractors.
//! `tango_core::world::halls` says where its walls and its roof are.

use super::houses::Shop;
use super::shape::{Bag, Shape};
use super::{CONCRETE, IRON, NightLight, Skin, TIMBER, TRIM};
use crate::roadside::{board_image, board_width, face};
use crate::scene::srgb;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI};
use tango_core::world::halls::{DOOR, Hall, SILL, THICK};
use tango_core::world::{Obstacle, World};

const TILE: Vec2 = Vec2::new(1.28, 2.56);
/// How many flats the roof is bent from.
const BENDS: usize = 20;
/// Doors and bench: the green the airfield had a lot of.
const GREEN: u32 = 0x4f6b58;
const OCHRE: u32 = 0xc98a2e;

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A point on the roof, `a` radians up from the +x side.
fn bent(r: f32, a: f32, z: f32) -> Vec3 {
    v(r * a.cos(), r * a.sin(), z)
}

/// Sheet bent over from one side of the slab to the other between two bends,
/// seen from outside or from under it.
fn arch(r: f32, z: (f32, f32), bends: std::ops::Range<usize>, inside: bool) -> Mesh {
    let mut s = Shape::default();
    let step = PI / BENDS as f32;
    for k in bends {
        let (a, b) = (k as f32 * step, (k + 1) as f32 * step);
        let uv = |a: f32, z: f32| Vec2::new(z / TILE.x, a * r / TILE.y);
        let mut quad = [(bent(r, a, z.1), uv(a, z.1)), (bent(r, a, z.0), uv(a, z.0)), (bent(r, b, z.0), uv(b, z.0)), (bent(r, b, z.1), uv(b, z.1))];
        if inside {
            quad.reverse();
        }
        s.sheet(&quad);
    }
    s.mesh()
}

/// One end wall under the arch, with the doorway left out of it if it has one.
fn end(r: f32, z: f32, door: bool, out: f32) -> Mesh {
    let mut s = Shape::default();
    let mut xs: Vec<f32> = (0..=BENDS).map(|k| -r * (k as f32 * PI / BENDS as f32).cos()).chain([-DOOR.x, DOOR.x]).collect();
    xs.sort_by(f32::total_cmp);
    let top = |x: f32| (r * r - x * x).max(0.0).sqrt();
    for w in xs.windows(2).filter(|w| w[1] - w[0] > 1e-3) {
        let foot = if door && ((w[0] + w[1]) * 0.5).abs() < DOOR.x { DOOR.y } else { 0.0 };
        let mut quad = [v(w[0], foot, z), v(w[1], foot, z), v(w[1], top(w[1]).max(foot), z), v(w[0], top(w[0]).max(foot), z)];
        if out < 0.0 {
            quad.reverse();
        }
        s.face(&quad, Vec3::X, Vec3::NEG_Y, TILE);
    }
    s.mesh()
}

pub(super) fn build(shop: &mut Shop, world: &World, root: Entity, ob: &Obstacle) {
    let Some(hall) = world.plots.halls.iter().find(|h| h.centre.distance(Vec2::new(ob.centre.x, ob.centre.z)) < 0.5) else { return };
    // Everything here is measured up from the slab.
    let root = shop.commands.spawn((Transform::from_xyz(0.0, hall.floor - ob.centre.y, 0.0), Visibility::Inherited, ChildOf(root))).id();
    let Shop { commands, meshes, materials, images, kit } = shop;
    let (r, long) = (hall.half.x, hall.half.y);
    let works = hall.tint == 2;
    let (tin, door, text) = if works { (0x8c3a2d, 0xb98a3c, "RAMSFOLD WORKS") } else { (0x7f8a88, GREEN, "SALTGRASS DEPOT") };
    // Along the hall, for one longer than the depot.
    let far = |z: f32| z * long / 5.8;
    let mut bag = Bag::default();
    let sheet = kit.skin(materials, images, Skin::Tin, tin, 2);
    let boards = kit.skin(materials, images, Skin::Planks, 0x9c5a3c, 1);
    let lining = kit.skin(materials, images, Skin::Planks, 0xb7aa8d, 0);
    let leaf = kit.skin(materials, images, Skin::Planks, door, 2);
    let trim = kit.flat(materials, TRIM);
    let slab = kit.flat(materials, CONCRETE);
    let iron = kit.flat(materials, IRON);
    let steel = kit.flat(materials, 0x5d6660);
    let wood = kit.flat(materials, TIMBER);
    let ochre = kit.flat(materials, OCHRE);

    // The slab, what shows of it on the low side, and the sill.
    bag.block(&slab, v(r * 2.0 + 0.16, 1.5, long * 2.0 + 0.1), v(0.0, -0.75, 0.0));
    sill(&mut bag, &slab, world, hall);

    // Weathered sheet outside, boards inside, and the skylights let into both.
    let (back, front) = (-long - 0.22, long + 0.22);
    let lights = [(far(-3.4), far(-1.9)), (far(0.3), far(1.8))];
    let sky = [6..8, BENDS - 8..BENDS - 6];
    let mut z = back;
    for (from, to) in lights.into_iter().chain([(front, front)]) {
        for (rad, inside) in [(r, false), (r - 0.09, true)] {
            let paint = if inside { &lining } else { &sheet };
            bag.add(paint, arch(rad, (z, from), 0..BENDS, inside), Transform::IDENTITY);
            if to > from {
                for solid in [0..sky[0].start, sky[0].end..sky[1].start, sky[1].end..BENDS] {
                    bag.add(paint, arch(rad, (from, to), solid, inside), Transform::IDENTITY);
                }
            }
        }
        z = to;
    }
    let pane = materials.add(StandardMaterial { base_color: Color::srgba(0.78, 0.88, 0.86, 0.42), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.5, cull_mode: None, double_sided: true, ..default() });
    for (from, to) in lights {
        for bends in sky.clone() {
            commands.spawn((Mesh3d(meshes.add(arch(r - 0.045, (from, to), bends, false))), MeshMaterial3d(pane.clone()), NotShadowCaster, Transform::IDENTITY, ChildOf(root)));
        }
    }
    // Steel hoops hold it all up, and stand proud of the sheet at each end.
    let step = PI / BENDS as f32;
    for (z, rad, deep) in [(-long + 0.35, r - 0.15, 0.09), (far(-3.4) - 0.15, r - 0.15, 0.09), (far(-1.9) + 0.15, r - 0.15, 0.09), (far(0.3) - 0.15, r - 0.15, 0.09), (far(1.8) + 0.15, r - 0.15, 0.09), (far(3.9), r - 0.15, 0.09), (back, r, 0.07), (front, r, 0.07)] {
        let paint = if z.abs() > long { &trim } else { &steel };
        for k in 0..BENDS {
            let a = (k as f32 + 0.5) * step;
            bag.turned(paint, v(0.1, 2.0 * rad * (step * 0.5).tan() + 0.02, deep), Transform::from_translation(bent(rad, a, z)).with_rotation(Quat::from_rotation_z(a)));
        }
    }

    // The two ends, inside and out.
    for (z, door, out) in [(long, true, 1.0), (long - THICK, true, -1.0), (-long, false, -1.0), (THICK - long, false, 1.0)] {
        let paint = if z.abs() < long { &lining } else { &boards };
        bag.add(paint, end(r - 0.05, z, door, out), Transform::IDENTITY);
    }
    // The doorway: a frame as deep as the wall, striped where people hit it.
    let deep = THICK + 0.08;
    for side in [-1.0, 1.0] {
        bag.block(&trim, v(0.12, DOOR.y, deep), v(side * (DOOR.x + 0.02), DOOR.y * 0.5, long - THICK * 0.5));
        for k in 0..4 {
            let paint = if k % 2 == 0 { &ochre } else { &iron };
            bag.block(paint, v(0.14, 0.22, deep + 0.02), v(side * (DOOR.x + 0.02), 0.11 + k as f32 * 0.22, long - THICK * 0.5));
        }
        // Its leaves hang from a rail, slid back out of the way.
        let mid = side * (DOOR.x + 0.95);
        bag.block(&leaf, v(1.72, 2.86, 0.07), v(mid, 1.49, long + 0.1));
        for y in [0.35, 2.6] {
            bag.block(&trim, v(1.72, 0.13, 0.03), v(mid, y, long + 0.15));
        }
        let brace = Vec2::new(1.5, 2.1);
        bag.turned(&trim, v(brace.length(), 0.12, 0.028), Transform::from_xyz(mid, 1.475, long + 0.149).with_rotation(Quat::from_rotation_z(side * brace.y.atan2(brace.x))));
        for x in [-0.6, 0.6] {
            bag.block(&iron, v(0.07, 0.3, 0.04), v(mid + x, 2.93, long + 0.16));
        }
    }
    bag.block(&trim, v(DOOR.x * 2.0 + 0.16, 0.12, deep), v(0.0, DOOR.y + 0.05, long - THICK * 0.5));
    bag.block(&iron, v(7.0, 0.06, 0.09), v(0.0, 3.06, long + 0.13));

    // The name, and a lamp to read it by.
    let (wide, tall) = (board_width(text) as f32 * 0.036, 13.0 * 0.036);
    let board = materials.add(StandardMaterial { base_color_texture: Some(images.add(board_image(text, 0xe9e4d6, 0x243b53))), perceptual_roughness: 0.85, ..default() });
    commands.spawn((Mesh3d(meshes.add(face(-wide * 0.5, wide * 0.5, tall, 0.0, false))), MeshMaterial3d(board), Transform::from_xyz(0.0, 3.24, long + 0.05), ChildOf(root)));
    let lens = kit.lens(materials);
    bag.block(&iron, v(0.05, 0.05, 0.62), v(0.0, 4.05, long + 0.3));
    bag.block(&iron, v(0.36, 0.06, 0.3), v(0.0, 4.02, long + 0.6));
    bag.block(&lens, v(0.26, 0.05, 0.2), v(0.0, 3.97, long + 0.6));
    commands.spawn((NightLight(170_000.0), PointLight { color: Color::srgb(1.0, 0.84, 0.62), intensity: 0.0, range: 18.0, shadows_enabled: false, ..default() }, Transform::from_xyz(0.0, 3.7, long + 1.0), ChildOf(root)));

    // The bay: where to stop, in what was left of the runway paint.
    let (bw, bl) = (1.25, 2.1);
    for side in [-1.0, 1.0] {
        bag.block(&ochre, v(0.07, 0.012, bl * 2.0), v(side * bw, 0.001, 0.4));
        for end in [-1.0, 1.0] {
            bag.block(&ochre, v(0.42, 0.012, 0.07), v(side * (bw - 0.21), 0.001, 0.4 + end * bl));
        }
    }
    let oil = kit.flat(materials, 0x5e5c57);
    for (x, z, size) in [(0.3, 0.9, 0.34), (-0.5, -0.4, 0.22), (0.1, 2.9, 0.27)] {
        bag.round(&oil, size, 0.006, Transform::from_xyz(x, 0.001, z).with_scale(Vec3::new(1.0, 1.0, 0.7)));
    }

    if works {
        // The long bed: two steel rails let into the slab, notched for clamps,
        // and a hoist on a beam across the bay to lift what is on it.
        for side in [-1.0, 1.0] {
            bag.block(&steel, v(0.11, 0.014, 6.4), v(side * 0.78, 0.001, 0.2));
            for k in 0..13 {
                bag.block(&iron, v(0.2, 0.012, 0.05), v(side * 0.78, 0.004, -2.8 + k as f32 * 0.5));
            }
        }
        let (y, z) = (3.75, -2.3);
        let span = (r * r - y * y).sqrt() - 0.12;
        for (dy, wide, tall) in [(0.13, 0.2, 0.035), (0.0, 0.045, 0.24), (-0.13, 0.2, 0.035)] {
            bag.block(&ochre, v(span * 2.0, tall, wide), v(0.0, y + dy, z));
        }
        for side in [-1.0, 1.0] {
            bag.block(&steel, v(0.14, 0.42, 0.34), v(side * (span - 0.05), y, z));
        }
        let x = -1.15;
        bag.block(&iron, v(0.46, 0.2, 0.36), v(x, y - 0.24, z));
        bag.round(&ochre, 0.15, 0.5, Transform::from_xyz(x, y - 0.42, z).with_rotation(Quat::from_rotation_z(FRAC_PI_2)));
        bag.round(&steel, 0.013, 0.9, Transform::from_xyz(x, y - 0.95, z));
        bag.block(&ochre, v(0.13, 0.2, 0.1), v(x, y - 1.45, z));
        bag.add(&steel, Torus::new(0.045, 0.08).mesh().minor_resolution(8).major_resolution(14).build(), Transform::from_xyz(x, y - 1.61, z).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
    }

    // Work lamps down the middle. They burn all day: it is a shed.
    let glow = materials.add(StandardMaterial { base_color: srgb(0xffe2a8), emissive: LinearRgba::rgb(7.0, 4.8, 2.4), ..default() });
    for z in [far(-3.0), far(0.4), far(3.6)] {
        bag.round(&iron, 0.012, 0.9, Transform::from_xyz(0.0, r - 0.55, z));
        bag.add(&leaf, Cone::new(0.3, 0.2).mesh().resolution(14).build(), Transform::from_xyz(0.0, r - 1.05, z));
        bag.add(&glow, Sphere::new(0.085).mesh().ico(2).unwrap(), Transform::from_xyz(0.0, r - 1.17, z));
        commands.spawn((PointLight { color: Color::srgb(1.0, 0.86, 0.66), intensity: 90_000.0, range: 7.5, shadows_enabled: false, ..default() }, Transform::from_xyz(0.0, r - 1.3, z), ChildOf(root)));
    }
    // The charging lead on its reel over the bay, out of reach of ears.
    bag.round(&ochre, 0.24, 0.13, Transform::from_xyz(0.75, 3.2, -1.2).with_rotation(Quat::from_rotation_z(FRAC_PI_2)));
    bag.round(&iron, 0.3, 0.02, Transform::from_xyz(0.68, 3.2, -1.2).with_rotation(Quat::from_rotation_z(FRAC_PI_2)));
    bag.round(&iron, 0.3, 0.02, Transform::from_xyz(0.82, 3.2, -1.2).with_rotation(Quat::from_rotation_z(FRAC_PI_2)));
    bag.block(&steel, v(0.06, 1.25, 0.06), v(0.75, 3.85, -1.2));
    bag.round(&iron, 0.014, 0.5, Transform::from_xyz(0.75, 2.83, -0.97));
    bag.block(&ochre, v(0.08, 0.14, 0.08), v(0.75, 2.55, -0.97));

    // Along the back wall: spare tyres on pegs, a ladder and a row of tins.
    let rubber = kit.flat(materials, 0x24262a);
    let inner = THICK - long;
    for (x, y, size) in [(-1.35, 1.75, 0.3), (-0.62, 1.7, 0.26), (0.05, 1.78, 0.3)] {
        bag.add(&rubber, Torus::new(size * 0.55, size).mesh().minor_resolution(8).major_resolution(18).build(), Transform::from_xyz(x, y, inner + 0.09).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
        bag.block(&wood, v(0.05, 0.05, 0.24), v(x, y + size * 0.5, inner + 0.12));
    }
    bag.block(&wood, v(2.6, 0.04, 0.26), v(-0.6, 2.35, inner + 0.13));
    for (k, hex) in [0x9a4a3a, 0xd9a520, 0x2f5f8f, 0xcfd2cc, 0x4f6b58, 0x9a4a3a, 0x8f989b].into_iter().enumerate() {
        let tin = kit.flat(materials, hex);
        bag.round(&tin, 0.075, 0.19, Transform::from_xyz(-1.7 + k as f32 * 0.36, 2.465, inner + 0.13));
    }
    for x in [1.25, 1.6] {
        bag.turned(&wood, v(0.05, 2.7, 0.07), Transform::from_xyz(x, 1.35, inner + 0.22).with_rotation(Quat::from_rotation_x(-0.09)));
    }
    for k in 0..8 {
        let y = 0.3 + k as f32 * 0.3;
        bag.block(&wood, v(0.35, 0.04, 0.05), v(1.425, y, inner + 0.22 + (1.35 - y) * 0.09));
    }
    // Petrol for a generator: a drum on brackets, and the hose off it on a hook.
    let red = kit.flat(materials, 0xa8412f);
    let (x, y, z) = (2.45, 2.05, inner + 0.33);
    let lying = Quat::from_rotation_z(FRAC_PI_2);
    bag.round(&red, 0.26, 0.84, Transform::from_xyz(x, y, z).with_rotation(lying));
    for dx in [-0.4, -0.14, 0.14, 0.4] {
        bag.round(&iron, 0.268, 0.025, Transform::from_xyz(x + dx, y, z).with_rotation(lying));
    }
    for dx in [-0.27, 0.27] {
        bag.block(&steel, v(0.05, 0.05, 0.58), v(x + dx, y - 0.27, inner + 0.29));
        bag.turned(&steel, v(0.04, 0.62, 0.04), Transform::from_xyz(x + dx, y - 0.48, inner + 0.23).with_rotation(Quat::from_rotation_x(0.8)));
    }
    bag.round(&ochre, 0.035, 0.09, Transform::from_xyz(x - 0.46, y - 0.16, z).with_rotation(lying));
    // Down from the tap, round the bottom and up to where it hangs.
    let hose: Vec<Vec3> = (0..=14).map(|k| k as f32 / 14.0).map(|t| v(x - 0.5 + 0.34 * t, y - 0.18 - 0.62 * t - 0.85 * (t * PI).sin(), z - 0.22 * t)).collect();
    for w in hose.windows(2) {
        let d = w[1] - w[0];
        bag.round(&rubber, 0.017, d.length() + 0.012, Transform::from_translation((w[0] + w[1]) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, d.normalize())));
    }
    let nozzle = hose[14];
    bag.block(&iron, v(0.05, 0.04, 0.14), v(nozzle.x, nozzle.y + 0.02, inner + 0.07));
    bag.turned(&ochre, v(0.04, 0.17, 0.05), Transform::from_translation(nozzle + v(0.0, 0.05, 0.0)).with_rotation(Quat::from_rotation_z(-0.35)));
    let tall = 13.0 * 0.018;
    let wide = board_width("PETROL") as f32 * 0.018;
    let board = materials.add(StandardMaterial { base_color_texture: Some(images.add(board_image("PETROL", 0xe9e4d6, 0xa8412f))), perceptual_roughness: 0.85, ..default() });
    commands.spawn((Mesh3d(meshes.add(face(-wide * 0.5, wide * 0.5, tall, 0.0, false))), MeshMaterial3d(board), Transform::from_xyz(x + 0.25, y - 0.72, inner + 0.03), ChildOf(root)));
    bag.spawn(commands, meshes, root);
}

/// The sill: from the slab down to however the yard lies.
fn sill(bag: &mut Bag, slab: &Handle<StandardMaterial>, world: &World, hall: &Hall) {
    let (wide, long) = (DOOR.x + 0.15, hall.half.y);
    let foot = |x: f32| {
        let p = hall.out(Vec2::new(x, long + SILL - 0.01));
        world.height(p.x, p.y) - hall.floor
    };
    let (l, r) = (v(-wide, foot(-wide), long + SILL), v(wide, foot(wide), long + SILL));
    let (tl, tr) = (v(-wide, 0.0, long), v(wide, 0.0, long));
    let down = Vec3::NEG_Y * 0.4;
    let mut s = Shape::default();
    s.face(&[l, r, tr, tl], Vec3::X, Vec3::Z, TILE);
    s.face(&[l + down, r + down, r, l], Vec3::X, Vec3::Y, TILE);
    s.face(&[r + down, tr + down, tr, r], Vec3::Z, Vec3::Y, TILE);
    s.face(&[tl + down, l + down, l, tl], Vec3::Z, Vec3::Y, TILE);
    bag.add(slab, s.mesh(), Transform::IDENTITY);
}

/// A painted board on two posts at the back of something along the wall on
/// +x, to be read from the bay. Its middle is `up` from the middle of that.
fn label(shop: &mut Shop, bag: &mut Bag, root: Entity, text: &str, back: f32, up: f32, paint: u32, ink: u32) {
    let post = shop.kit.flat(shop.materials, IRON);
    let (wide, tall) = (board_width(text) as f32 * 0.02, 13.0 * 0.02);
    for z in [-1.0, 1.0] {
        bag.block(&post, v(0.04, up + tall * 0.5, 0.04), v(back, (up + tall * 0.5) * 0.5, z * wide * 0.36));
    }
    bag.block(&post, v(0.03, tall + 0.03, wide + 0.03), v(back - 0.03, up, 0.0));
    let board = shop.materials.add(StandardMaterial { base_color_texture: Some(shop.images.add(board_image(text, paint, ink))), perceptual_roughness: 0.85, ..default() });
    let turn = Quat::from_rotation_y(-FRAC_PI_2);
    shop.commands.spawn((Mesh3d(shop.meshes.add(face(-wide * 0.5, wide * 0.5, tall, 0.0, false))), MeshMaterial3d(board), Transform::from_xyz(back - 0.055, up, 0.0).with_rotation(turn), ChildOf(root)));
}

/// One step of the rack that a driver's own parts are kept on.
pub(super) fn rack(shop: &mut Shop, root: Entity, ob: &Obstacle) {
    let h = ob.half;
    let mut bag = Bag::default();
    let wood = shop.kit.flat(shop.materials, 0x8a6a45);
    let dark = shop.kit.flat(shop.materials, TIMBER);
    let blue = shop.kit.skin(shop.materials, shop.images, Skin::Planks, 0x3d5a70, 1);
    let chalk = shop.kit.flat(shop.materials, 0xe9e4d6);
    bag.block(&blue, v(h.x * 2.0 - 0.06, h.y * 2.0 - 0.05, h.z * 2.0 - 0.06), v(0.02, -0.025, 0.0));
    bag.block(&wood, v(h.x * 2.0, 0.05, h.z * 2.0), v(0.0, h.y - 0.025, 0.0));
    for z in [-1.0, 0.0, 1.0] {
        bag.block(&dark, v(0.05, h.y * 2.0 - 0.05, 0.08), v(-h.x + 0.03, -0.025, z * (h.z - 0.04)));
    }
    // Every place has its number.
    for k in 0..8 {
        bag.block(&chalk, v(0.006, 0.03, 0.09), v(-h.x - 0.002, h.y - 0.025, (k as f32 - 3.5) * h.z * 0.24));
    }
    if ob.tint == 1 {
        label(shop, &mut bag, root, "YOUR PARTS", h.x - 0.02, h.y + 0.62, 0xe9e4d6, 0x3d5a70);
    }
    bag.spawn(shop.commands, shop.meshes, root);
}

/// The workbench, its back to the wall on -x, and with `tint` 1 the counter
/// across from it that parts for sale stand on.
pub(super) fn bench(shop: &mut Shop, root: Entity, ob: &Obstacle) {
    let Shop { commands, meshes, materials, images, kit } = shop;
    let h = ob.half;
    let mut bag = Bag::default();
    let wood = kit.flat(materials, 0x8a6a45);
    let dark = kit.flat(materials, TIMBER);
    let iron = kit.flat(materials, IRON);
    let steel = kit.flat(materials, 0x9aa1a0);
    let green = kit.skin(materials, images, Skin::Planks, GREEN, 1);
    let ochre = kit.flat(materials, OCHRE);
    bag.block(&wood, v(h.x * 2.0, 0.08, h.z * 2.0), v(0.0, h.y - 0.04, 0.0));
    if ob.tint == 1 {
        bag.block(&green, v(h.x * 2.0 - 0.1, h.y * 2.0 - 0.08, h.z * 2.0 - 0.1), v(0.0, -0.04, 0.0));
        bag.block(&ochre, v(0.02, 0.06, h.z * 2.0), v(-h.x - 0.005, h.y - 0.04, 0.0));
        label(shop, &mut bag, root, "FOR SALE", h.x - 0.02, h.y + 0.8, OCHRE, 0x2a2a28);
        return bag.spawn(shop.commands, shop.meshes, root);
    }
    for z in [-1.0, 0.0, 1.0] {
        for x in [-1.0, 1.0] {
            bag.block(&dark, v(0.09, h.y * 2.0 - 0.08, 0.09), v(x * (h.x - 0.06), -0.04, z * (h.z - 0.06)));
        }
    }
    bag.block(&dark, v(h.x * 2.0 - 0.1, 0.04, h.z * 2.0 - 0.1), v(0.0, -h.y * 0.45, 0.0));
    for (k, (z, size)) in [(-1.25, v(0.4, 0.26, 0.5)), (-0.55, v(0.36, 0.2, 0.42)), (0.3, v(0.44, 0.28, 0.6)), (1.15, v(0.36, 0.22, 0.4))].into_iter().enumerate() {
        bag.block(if k % 2 == 0 { &green } else { &ochre }, size, v(0.0, -h.y * 0.45 + 0.02 + size.y * 0.5, z));
    }
    // A vice at one end, a radio at the other.
    bag.block(&iron, v(0.2, 0.1, 0.16), v(0.18, h.y + 0.05, h.z - 0.35));
    bag.block(&steel, v(0.06, 0.12, 0.2), v(0.24, h.y + 0.16, h.z - 0.35));
    bag.block(&steel, v(0.06, 0.12, 0.2), v(0.36, h.y + 0.16, h.z - 0.35));
    bag.round(&steel, 0.018, 0.3, Transform::from_xyz(0.44, h.y + 0.1, h.z - 0.35).with_rotation(Quat::from_rotation_z(FRAC_PI_2)));
    bag.block(&ochre, v(0.13, 0.2, 0.34), v(-0.2, h.y + 0.1, 0.35 - h.z));
    bag.turned(&steel, v(0.008, 0.45, 0.008), Transform::from_xyz(-0.24, h.y + 0.4, 0.22 - h.z).with_rotation(Quat::from_rotation_x(0.25)));
    // Tools on a board, each over its own painted shadow.
    let (x, y) = (-h.x - 0.1, h.y + 0.62);
    bag.block(&wood, v(0.04, 0.8, h.z * 1.7), v(x, y, 0.0));
    let shadow = kit.flat(materials, 0xe9e4d6);
    for (k, (tall, wide)) in [(0.46, 0.05), (0.4, 0.05), (0.34, 0.045), (0.28, 0.04), (0.5, 0.16), (0.36, 0.2), (0.42, 0.07)].into_iter().enumerate() {
        let z = -h.z * 0.72 + k as f32 * h.z * 0.24;
        let at = |out: f32| v(x + out, y + 0.3 - tall * 0.5, z);
        bag.block(&shadow, v(0.006, tall + 0.04, wide + 0.04), at(0.023));
        // One is always out on loan.
        if k == 5 {
            continue;
        }
        bag.block(if k % 3 == 2 { &ochre } else { &steel }, v(0.025, tall, wide * 0.6), at(0.04));
        bag.block(&steel, v(0.03, 0.08, wide * 1.3), at(0.042) + Vec3::Y * (tall * 0.5 - 0.04));
    }
    bag.spawn(commands, meshes, root);
}
