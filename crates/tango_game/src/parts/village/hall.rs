// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The depot: a round-roofed tin hut off the old airfield, lined with boards
//! by whoever has kept it since, and what there is to work with inside.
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
    let text = "SALTGRASS DEPOT";
    // Along the hall, for one longer than the depot.
    let far = |z: f32| z * long / 5.8;
    let mut bag = Bag::default();
    let sheet = kit.skin(materials, images, Skin::Tin, 0xe45324, 1);
    let boards = kit.skin(materials, images, Skin::Planks, 0x23555a, 1);
    let lining = kit.skin(materials, images, Skin::Planks, 0xb7aa8d, 0);
    let leaf = kit.skin(materials, images, Skin::Planks, GREEN, 2);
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
    // Two bands of pale sheet wrap right over the barrel. Keep the same
    // corrugation pitch and phase as the red sheets beside them.
    let stripe = kit.skin(materials, images, Skin::Tin, TRIM, 1);
    let mut z = back;
    for (from, to) in lights.into_iter().chain([(front, front)]) {
        for (rad, inside) in [(r, false), (r - 0.09, true)] {
            let paint = if inside { &lining } else { &sheet };
            if !inside && (z == back || from == front) {
                let start = if z == back { back + 0.55 } else { front - 1.45 };
                for (a, b, coat) in [(z, start, paint), (start, start + 0.9, &stripe), (start + 0.9, from, paint)] {
                    bag.add(coat, arch(rad, (a, b), 0..BENDS, false), Transform::IDENTITY);
                }
            } else {
                bag.add(paint, arch(rad, (z, from), 0..BENDS, inside), Transform::IDENTITY);
            }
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
    // The uphill approach sees only the blind end. A painted spanner
    // between two coach lines marks the workshop on that side too.
    let badge = Transform::from_xyz(0.0, 2.1, -long - 0.018).with_rotation(Quat::from_rotation_y(PI));
    bag.add(&trim, spanner(), badge * Transform::from_rotation(Quat::from_rotation_z(-0.72)));
    for side in [-1.0, 1.0] {
        for (y, width, height) in [(0.12, 2.1, 0.19), (-0.12, 1.65, 0.09)] {
            bag.add(&trim, face(-width * 0.5, width * 0.5, height, 0.0, false), badge * Transform::from_xyz(side * (1.38 + width * 0.5), y, 0.0));
        }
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

    // Backlit enamel on all four faces of the roof ventilator.
    let lettering = images.add(board_image("DEPOT", 0x12343c, 0xffefba));
    let sign = materials.add(StandardMaterial {
        base_color_texture: Some(lettering.clone()),
        emissive_texture: Some(lettering),
        emissive: LinearRgba::rgb(2.5, 2.1, 1.6),
        ..default()
    });
    cupola(&mut bag, hall, &boards, &sheet, &trim, &iron, &lens, &sign);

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
    // Petrol: a drum on brackets, and the hose off it on a hook.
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

/// The workbench, its back to the wall on -x.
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

/// A ring at one end, open jaws at the other. Flat so it casts no
/// separate shadow like a tool hanging off the wall.
fn spanner() -> Mesh {
    let mut s = Shape::default();
    let mut panel = |xy: [(f32, f32); 4]| {
        s.face(&xy.map(|(x, y)| v(x, y, 0.0)), Vec3::X, Vec3::Y, TILE);
    };
    for i in 0..16 {
        let point = |k: i32, r: f32| {
            let (sin, cos) = (k as f32 * PI / 8.0).sin_cos();
            (r * cos, r * sin - 1.16)
        };
        panel([point(i, 0.4), point(i + 1, 0.4), point(i + 1, 0.2), point(i, 0.2)]);
    }
    panel([(-0.18, -0.83), (0.18, -0.83), (0.18, 0.65), (-0.18, 0.65)]);
    panel([(-0.18, 0.65), (0.18, 0.65), (0.54, 1.03), (-0.54, 1.03)]);
    for side in [-1.0, 1.0] {
        let mut jaw = [(0.26, 1.03), (0.54, 1.03), (0.50, 1.36), (0.26, 1.55)].map(|(x, y)| (x * side, y));
        if side < 0.0 {
            jaw.reverse();
        }
        panel(jaw);
    }
    s.mesh()
}

/// Built up from the crown of the arch. The skirt dips into the curve,
/// with a bank of louvers under the sign and a glazed lantern above it.
#[allow(clippy::too_many_arguments)]
fn cupola(bag: &mut Bag, hall: &Hall, siding: &Handle<StandardMaterial>, tin: &Handle<StandardMaterial>, trim: &Handle<StandardMaterial>, iron: &Handle<StandardMaterial>, glass: &Handle<StandardMaterial>, sign: &Handle<StandardMaterial>) {
    let (centre, half) = hall.cupola();
    let w = half.x;
    let top = centre + Vec3::Y * half.y;
    let at = |below| top - Vec3::Y * below;
    let eave = w + 0.29;
    // Seat the skirt on the arch without a box poking through the ceiling.
    let mut skirt = Shape::default();
    let bottom = |x: f32| (hall.half.x.powi(2) - x * x).sqrt() - 0.04;
    for side in [-1.0, 1.0] {
        let turn = Quat::from_rotation_y(if side < 0.0 { PI } else { 0.0 });
        let point = |x, y, z| turn * v(x, y, z);
        let high = top.y - 0.7;
        skirt.face(&[point(w, bottom(w), w), point(w, bottom(w), -w), point(w, high, -w), point(w, high, w)], Vec3::Z, Vec3::NEG_Y, TILE);
        for k in -3..3 {
            let (a, b) = (w * k as f32 / 3.0, w * (k + 1) as f32 / 3.0);
            skirt.face(&[point(a, bottom(a), w), point(b, bottom(b), w), point(b, high, w), point(a, high, w)], Vec3::X, Vec3::NEG_Y, TILE);
        }
    }
    bag.add(siding, skirt.mesh(), Transform::from_xyz(0.0, 0.0, centre.z));
    for (drop, radius, thick, paint) in [(3.62, w + 0.09, 0.12, trim), (2.65, w + 0.13, 0.12, trim), (1.36, w + 0.1, 0.12, trim), (0.76, eave, 0.14, iron), (0.67, eave, 0.09, trim)] {
        bag.block(paint, v(radius * 2.0, thick, radius * 2.0), at(drop));
    }
    let mut cap = Shape::default();
    for side in 0..4 {
        let yaw = Quat::from_rotation_y(side as f32 * FRAC_PI_2);
        let wall = |x, drop, depth| Transform::from_translation(at(drop) + yaw * v(x, 0.0, w + depth)).with_rotation(yaw);
        bag.add(sign, face(0.13 - w, w - 0.13, 1.13, 0.0, false), wall(0.0, 2.0, 0.045));
        #[expect(clippy::approx_constant, reason = "Vertical distance in metres, not an angle")]
        let drop = 3.14;
        bag.turned(iron, v(2.0 * w - 0.28, 0.84, 0.06), wall(0.0, drop, 0.01));
        for row in 0..4 {
            bag.turned(siding, v(2.0 * w - 0.28, 0.06, 0.22), wall(0.0, 2.82 + row as f32 * 0.2, 0.08) * Transform::from_rotation(Quat::from_rotation_x(0.55)));
        }
        bag.turned(glass, v(2.0 * w - 0.2, 0.5, 0.05), wall(0.0, 1.06, 0.01));
        for k in -1..=1 {
            bag.turned(iron, v(0.06, 0.54, 0.08), wall(k as f32 * 0.81, 1.06, 0.04));
        }
        bag.turned(trim, v(0.16, 2.84, 0.16), wall(w - 0.03, 2.21, -0.03));
        cap.face(&[yaw * v(-eave, -0.64, eave), yaw * v(eave, -0.64, eave), Vec3::ZERO], yaw * Vec3::X, yaw * Vec3::Z, TILE);
    }
    bag.add(tin, cap.mesh(), Transform::from_translation(top));
}
