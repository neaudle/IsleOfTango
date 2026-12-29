// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The insides of the houses people live in, laid out as `people::rooms`
//! says: a scrubbed table under a lamp, a black stove, a settee with a
//! blanket over its arm, a stair like a ladder up through the ceiling. The
//! glass is real, so whoever is at the table can be seen from the street.
//! From far off it is only a lit window, and the room behind it is put away.

mod taproom;

use crate::scene::srgb;
use crate::village::{Bag, Kit, Skin};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use tango_core::game::{DUSK, sun_height};
use tango_core::people::rooms::{self, Layout, NIGHT, TABLE, TALL};
use tango_core::people::pantry::{self, WHOLE};
use tango_core::people::SEAT;
use tango_core::world::Obstacle;

/// Past this the windows are only lights, m. They clear on the way in to `NEAR`.
pub const FAR: f32 = 75.0;
const NEAR: f32 = 45.0;
/// Near enough for the shape of the window to be thrown on the grass, m.
const THROWN: f32 = 26.0;
/// A stove with a fire in it, between the bars.
const GLOW: LinearRgba = LinearRgba::rgb(2.2, 0.55, 0.06);
/// How bright the lamp over the table is.
const LAMP: f32 = 190_000.0;

const WALLS: [u32; 5] = [0xd9cba6, 0xa9bfae, 0xc9b08c, 0x9fb4bd, 0xd2b3a0];
const CLOTHS: [u32; 6] = [0xa63b30, 0x2f6fa8, 0xdba628, 0x3b7a5a, 0x7b3f5c, 0x35505f];
const PALE: u32 = 0xe9e0c8;

/// A house with somebody living in it, as far as its windows go.
#[derive(Component)]
pub struct Lived {
    house: usize,
    glass: Handle<StandardMaterial>,
    /// The small window up in the gable, where the beds are.
    loft: Handle<StandardMaterial>,
    shade: Handle<StandardMaterial>,
    /// How far the light of it goes. A big room takes more.
    reach: f32,
    /// How the glass was last left: lamp lit, loft lit, how clear in tenths.
    was: Option<(bool, bool, bool, u8)>,
}

/// What shows between the bars of a house's stove.
#[derive(Component)]
struct Ember {
    house: usize,
    paint: Handle<StandardMaterial>,
    lit: bool,
}

/// What is left of a pie on the counter: the dish it is in, which is 0, and
/// each of its slices.
#[derive(Component)]
struct Pie {
    house: usize,
    slice: u8,
}

/// Stood on the counter, or on the table once somebody has sat down there.
#[derive(Component)]
struct Candle {
    spots: [Vec3; 2],
}

#[derive(Component)]
struct CandleLight;

pub const CRUST: u32 = 0xc98f45;
pub const PLUM: u32 = 0x6e2338;
/// How bright a candle is, beside `LAMP`.
const CANDLE: f32 = 28_000.0;

/// An eighth of something round, lying flat with its point at the middle
/// and its rim towards -z.
pub fn wedge(r: f32, thick: f32) -> Mesh {
    let side = Extrusion::new(CircularSector::new(r, std::f32::consts::PI / WHOLE as f32 * 0.97), thick);
    Mesh::from(side).rotated_by(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
}

/// Everything that is only worth drawing from close by.
#[derive(Component)]
pub struct Inside;

/// Whether it is the one that throws the shadows.
#[derive(Component)]
pub struct RoomLamp(bool);

/// Put the glass in and the furniture round the room. `root` is the house,
/// whose own middle is `ob`'s, with the floor at `h.y - TALL`. Returns what
/// the little window in the gable is glazed with.
#[allow(clippy::too_many_arguments)]
pub fn furnish(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, images: &mut Assets<Image>, kit: &mut Kit, root: Entity, ob: &Obstacle, house: usize, r: impl Fn(u32) -> f32) -> Handle<StandardMaterial> {
    let h = ob.half;
    let base = h.y - TALL;
    let lay = Layout::of(ob);
    let glass = materials.add(StandardMaterial { base_color: srgb(0x26323c), perceptual_roughness: 0.12, alpha_mode: AlphaMode::Blend, cull_mode: None, double_sided: true, ..default() });
    let loft = materials.add(StandardMaterial { base_color: srgb(0x26323c), perceptual_roughness: 0.25, ..default() });
    let shade = materials.add(StandardMaterial { base_color: srgb(0xe8d8a8), perceptual_roughness: 0.8, ..default() });
    let mut panes = Bag::default();
    for p in rooms::panes(ob) {
        let c = p.centre(h) + Vec3::Y * base;
        let size = if p.out.x == 0.0 { Vec3::new(p.size.x, p.size.y, 0.01) } else { Vec3::new(0.01, p.size.y, p.size.x) };
        panes.block(&glass, size, c - p.out * 0.03);
    }
    for (paint, mesh) in panes.into_parts() {
        commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(paint), NotShadowCaster, Transform::IDENTITY, ChildOf(root)));
    }

    let v = Vec3::new;
    let at = |p: Vec2, y: f32| Vec3::new(p.x, base + y, p.y);
    let pick = |salt: u32, from: &[u32]| from[(r(salt) * from.len() as f32) as usize % from.len()];
    let mut bag = Bag::default();
    let wall = kit.skin(materials, images, Skin::Boards, pick(60, &WALLS), 0);
    let boards = kit.skin(materials, images, Skin::Planks, 0x8a6a48, 0);
    let deal = kit.flat(materials, pick(61, &[0xb08a5c, 0x9a7550, 0xc0a070]));
    let dark = kit.flat(materials, 0x5b4636);
    let pale = kit.flat(materials, PALE);
    let iron = kit.flat(materials, 0x2a2c2e);
    let steel = kit.flat(materials, 0x9aa0a2);
    let painted = kit.flat(materials, pick(62, &[0x5f8a86, 0x8c3a2d, 0x6c8799, 0xc9a24a]));
    let cloth = kit.flat(materials, pick(63, &CLOTHS));
    let throw = kit.flat(materials, pick(64, &CLOTHS));
    let weave = kit.flat(materials, pick(65, &CLOTHS));
    let ember = materials.add(StandardMaterial { base_color: srgb(0xff8a3a), emissive: GLOW, ..default() });
    commands.spawn((Ember { house, paint: ember.clone(), lit: true }, ChildOf(root)));

    // Boarded walls, a plank floor, and a ceiling with a hatch in it.
    bag.add(&wall, crate::village::pierced(ob, &[Vec3::Z, Vec3::NEG_Z, Vec3::X, Vec3::NEG_X], lay.half.x, lay.half.y, base, h.y, base, Vec2::new(2.56, 1.28)), Transform::IDENTITY);
    bag.block(&boards, v(lay.half.x * 2.0, 0.02, lay.half.y * 2.0), at(Vec2::ZERO, -0.01));
    let (top, hatch) = (TALL - 0.02, 0.46);
    let (left, right) = (lay.stair.x - hatch + lay.half.x, lay.half.x - lay.stair.x - hatch);
    let deep = lay.stair.y + hatch + 0.3 + lay.half.y;
    bag.block(&pale, v(left, 0.03, deep), at(Vec2::new(-lay.half.x + left * 0.5, -lay.half.y + deep * 0.5), top));
    bag.block(&pale, v(right, 0.03, deep), at(Vec2::new(lay.half.x - right * 0.5, -lay.half.y + deep * 0.5), top));
    bag.block(&pale, v(lay.half.x * 2.0, 0.03, lay.half.y * 2.0 - deep), at(Vec2::new(0.0, deep * 0.5), top));
    for k in 0..4 {
        let x = -lay.half.x + (k as f32 + 0.5) * lay.half.x * 0.5;
        if (x - lay.stair.x).abs() > hatch + 0.1 {
            bag.block(&dark, v(0.12, 0.12, lay.half.y * 2.0), at(Vec2::new(x, 0.0), top - 0.07));
        }
    }
    // The skirting, and the paint gone from it where tails go by.
    for s in [-1.0, 1.0] {
        bag.block(&deal, v(0.03, 0.14, lay.half.y * 2.0), at(Vec2::new(s * (lay.half.x - 0.015), 0.0), 0.07));
        bag.block(&deal, v(lay.half.x * 2.0, 0.14, 0.03), at(Vec2::new(0.0, s * (lay.half.y - 0.015)), 0.07));
    }

    // The door from inside, pegs beside it with a coat on, and boots.
    bag.block(&pale, v(1.14, 2.12, 0.04), at(Vec2::new(0.0, lay.half.y - 0.02), 1.06));
    bag.block(&painted, v(0.94, 2.0, 0.06), at(Vec2::new(0.0, lay.half.y - 0.03), 1.0));
    bag.block(&deal, v(0.44, 0.08, 0.03), at(Vec2::new(0.84, lay.half.y - 0.03), 1.75));
    bag.block(&throw, v(0.3, 0.85, 0.12), at(Vec2::new(0.8, lay.half.y - 0.09), 1.3));
    for (k, x) in [0.66, 0.84].into_iter().enumerate() {
        bag.block(&iron, v(0.11, 0.26, 0.13), at(Vec2::new(x, lay.half.y - 0.14), 0.14));
        bag.block(&iron, v(0.11, 0.09, 0.26), at(Vec2::new(x, lay.half.y - 0.2 - 0.03 * k as f32), 0.05));
    }

    // The table and its stools, and what is always on it.
    let turned = |x: f32, z: f32| if lay.public { Vec2::new(z, x) } else { Vec2::new(x, z) };
    let slab = |x: f32, y: f32, z: f32| turned(x, z).extend(y).xzy();
    for (k, t) in lay.tables().into_iter().enumerate() {
        bag.block(&deal, slab(TABLE.x * 2.0, 0.05, TABLE.z * 2.0), at(t, TABLE.y - 0.025));
        for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            bag.block(&dark, v(0.07, TABLE.y - 0.05, 0.07), at(t + turned(sx * (TABLE.x - 0.08), sz * (TABLE.z - 0.07)), (TABLE.y - 0.05) * 0.5));
        }
        for n in 0..4 {
            let s = lay.stool(k as u8 * 4 + n);
            bag.round(&dark, 0.21, 0.05, Transform::from_translation(at(s, SEAT - 0.025)));
            for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                bag.block(&dark, v(0.04, SEAT - 0.05, 0.04), at(s + Vec2::new(sx, sz) * 0.12, (SEAT - 0.05) * 0.5));
            }
        }
        bag.block(&cloth, slab(0.42, 0.012, TABLE.z * 2.0 + 0.02), at(t, TABLE.y + 0.004));
        bag.round(&steel, 0.13, 0.17, Transform::from_translation(at(t + turned(-0.05, 0.02), TABLE.y + 0.09)));
        bag.round(&iron, 0.135, 0.02, Transform::from_translation(at(t + turned(-0.05, 0.02), TABLE.y + 0.18)));
        bag.block(&kit.flat(materials, 0xb5793a), slab(0.24, 0.1, 0.13), at(t + turned(0.42, 0.05), TABLE.y + 0.05));
        for (dx, dz) in [(-0.45, -0.2), (0.45, -0.24), (-0.4, 0.22)] {
            bag.round(&pale, 0.1, 0.015, Transform::from_translation(at(t + turned(dx, dz), TABLE.y + 0.01)));
        }
        // The lamp hung low over it.
        bag.round(&iron, 0.008, 0.62, Transform::from_translation(at(t, TALL - 0.33)));
        bag.add(&shade, Cone::new(0.24, 0.2).mesh().resolution(14).build(), Transform::from_translation(at(t, TALL - 0.72)));
    }

    if lay.public {
        taproom::fit(&mut bag, materials, kit, &shade, &lay, base);
    } else {
        // Along the back wall: cupboards, a worktop with a ring on it, a shelf.
        let c = lay.counter;
        let long = (c.x + 0.3 + lay.half.x).max(1.2) - 0.05;
        let mid = Vec2::new(-lay.half.x + long * 0.5 + 0.03, -lay.half.y + 0.27);
        bag.block(&painted, v(long, 0.86, 0.5), at(mid, 0.45));
        bag.block(&deal, v(long + 0.04, 0.05, 0.56), at(mid + Vec2::new(0.0, 0.02), 0.91));
        for k in 0..4 {
            let x = mid.x - long * 0.5 + long * (k as f32 + 0.5) / 4.0;
            bag.block(&pale, v(long / 4.0 - 0.08, 0.62, 0.02), at(Vec2::new(x, mid.y + 0.255), 0.45));
            bag.block(&iron, v(0.05, 0.03, 0.03), at(Vec2::new(x + 0.12, mid.y + 0.275), 0.68));
        }
        bag.round(&iron, 0.15, 0.03, Transform::from_translation(at(Vec2::new(c.x + 0.1, mid.y + 0.04), 0.95)));
        bag.round(&steel, 0.14, 0.12, Transform::from_translation(at(Vec2::new(c.x + 0.1, mid.y + 0.04), 1.02)));
        for (k, x) in [-0.62, -0.42, 0.5].into_iter().enumerate() {
            let jar = [&weave, &pale, &cloth][k];
            bag.round(jar, 0.07, 0.2, Transform::from_translation(at(Vec2::new(c.x + x, mid.y - 0.12), 1.03)));
        }
        for y in [2.32, 2.62] {
            bag.block(&deal, v(1.5, 0.03, 0.2), at(Vec2::new(c.x, -lay.half.y + 0.11), y));
            for k in 0..6 {
                let paint = [&cloth, &pale, &weave, &throw, &steel, &painted][(k + (y * 10.0) as usize) % 6];
                let tall = 0.1 + 0.08 * r(70 + k as u32);
                bag.round(paint, 0.055, tall, Transform::from_translation(at(Vec2::new(c.x - 0.6 + k as f32 * 0.24, -lay.half.y + 0.12), y + 0.015 + tall * 0.5)));
            }
        }
    }

    // The stove on its slab, with its pipe straight up through the roof.
    let s = lay.stove;
    bag.block(&kit.flat(materials, 0x77756f), v(0.9, 0.03, 0.95), at(s, 0.015));
    bag.block(&iron, v(0.56, 0.62, 0.5), at(s, 0.47));
    bag.block(&iron, v(0.64, 0.05, 0.58), at(s, 0.8));
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        bag.block(&iron, v(0.06, 0.16, 0.06), at(s + Vec2::new(sx * 0.22, sz * 0.19), 0.09));
    }
    bag.block(&ember, v(0.3, 0.17, 0.01), at(s + Vec2::new(0.0, 0.253), 0.46));
    for k in -1..=1 {
        bag.block(&iron, v(0.02, 0.19, 0.02), at(s + Vec2::new(k as f32 * 0.08, 0.258), 0.46));
    }
    bag.round(&iron, 0.085, TALL - 0.8, Transform::from_translation(at(s - Vec2::Y * 0.1, 0.8 + (TALL - 0.8) * 0.5)));
    bag.round(&steel, 0.11, 0.16, Transform::from_translation(at(s + Vec2::new(-0.14, 0.1), 0.9)));
    // Logs beside it.
    for k in 0..5 {
        let (x, y) = (0.5 + 0.13 * (k % 3) as f32 + if k > 2 { 0.065 } else { 0.0 }, 0.09 + if k > 2 { 0.11 } else { 0.0 });
        bag.round(&dark, 0.06, 0.42, Transform::from_translation(at(s + Vec2::new(x, -0.2), y)).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)));
    }

    // The settee, its seat as high as every seat here is, open below at the
    // back for tails.
    let e = lay.settee;
    bag.block(&weave, v(0.62, 0.2, 1.9), at(e + Vec2::new(0.02, 0.0), SEAT - 0.1));
    bag.block(&weave, v(0.14, 0.5, 1.9), at(e + Vec2::new(0.38, 0.0), SEAT + 0.4));
    for z in [-1.02, 1.02] {
        bag.block(&weave, v(0.74, 0.3, 0.16), at(e + Vec2::new(0.06, z), SEAT + 0.12));
        bag.block(&dark, v(0.6, SEAT - 0.18, 0.08), at(e + Vec2::new(0.06, z), (SEAT - 0.18) * 0.5));
    }
    bag.block(&throw, v(0.76, 0.32, 0.18), at(e + Vec2::new(0.05, 1.02), SEAT + 0.13));
    bag.turned(&cloth, v(0.12, 0.34, 0.34), Transform::from_translation(at(e + Vec2::new(0.25, -0.78), SEAT + 0.17)).with_rotation(Quat::from_rotation_z(-0.25)));

    if !lay.public {
        // The rug, in bands, and a little boat somebody left on it.
        let g = lay.rug;
        bag.block(&throw, v(2.3, 0.012, 1.6), at(g, 0.006));
        bag.block(&cloth, v(2.0, 0.014, 1.32), at(g, 0.008));
        bag.block(&pale, v(1.66, 0.016, 1.0), at(g, 0.01));
        bag.block(&weave, v(1.5, 0.018, 0.86), at(g, 0.012));
        let boat = g + Vec2::new(-0.12, 0.12);
        bag.block(&painted, v(0.2, 0.05, 0.08), at(boat, 0.045));
        bag.block(&pale, v(0.012, 0.14, 0.012), at(boat, 0.13));
        bag.block(&pale, v(0.08, 0.08, 0.006), at(boat + Vec2::X * 0.045, 0.14));
    }

    // The stair: two rails and treads, near enough a ladder.
    for sx in [-0.3, 0.3] {
        bag.turned(&deal, v(0.05, TALL + 0.1, 0.12), Transform::from_translation(at(lay.stair + Vec2::new(sx, -0.02), TALL * 0.5)).with_rotation(Quat::from_rotation_x(-0.19)));
    }
    for k in 1..11 {
        let y = k as f32 * 0.27;
        bag.block(&deal, v(0.58, 0.035, 0.15), at(lay.stair + Vec2::new(0.0, -0.02 - (y - TALL * 0.5) * 0.19), y));
    }

    // Books by the settee, and pictures of the sea.
    let shelf = Vec2::new(lay.half.x - 0.14, -lay.half.y + 0.5);
    bag.block(&dark, v(0.26, 1.5, 0.9), at(shelf, 0.75));
    for row in 0..4 {
        for k in 0..7 {
            let paint = [&cloth, &throw, &pale, &weave, &painted][(k * 3 + row) % 5];
            let tall = 0.2 + 0.08 * r(80 + (row * 7 + k) as u32);
            bag.block(paint, v(0.03, tall, 0.085), at(shelf + Vec2::new(-0.135, -0.36 + k as f32 * 0.115), 0.1 + row as f32 * 0.36 + tall * 0.5));
        }
    }
    let sea = kit.flat(materials, 0x3f6f8f);
    let sky = kit.flat(materials, 0xe2b98a);
    for s in [-1.0, 1.0] {
        let p = Vec2::new(s * (lay.half.x - 0.02), 0.0);
        bag.block(&dark, v(0.03, 0.44, 0.56), at(p, 1.75));
        bag.block(&sky, v(0.04, 0.17, 0.48), at(p, 1.85));
        bag.block(&sea, v(0.04, 0.19, 0.48), at(p, 1.67));
    }
    // Curtains, drawn back.
    for p in rooms::panes(ob).into_iter().take(6) {
        let c = p.centre(h) - p.out * 0.15;
        let side = if p.out.x == 0.0 { Vec3::X } else { Vec3::Z };
        let thick = p.out.abs() * 0.05;
        for s in [-1.0, 1.0] {
            let hung = c + side * s * (p.size.x * 0.5 + 0.06);
            bag.block(&cloth, side * 0.2 + thick + Vec3::Y * (p.size.y + 0.25), hung + Vec3::Y * (base + 0.02));
        }
        bag.block(&dark, side * (p.size.x + 0.5) + thick * 0.6 + Vec3::Y * 0.03, c + Vec3::Y * (base + p.size.y * 0.5 + 0.15));
    }

    let inside = commands.spawn((Inside, Transform::IDENTITY, Visibility::Hidden, ChildOf(root))).id();
    bag.spawn(commands, meshes, inside);
    if !lay.public {
        // Between the pot and the jars, on the nights there is one.
        let dish = commands.spawn((Pie { house, slice: 0 }, Transform::from_translation(at(Vec2::new(lay.counter.x - 0.21, -lay.half.y + 0.35), 0.935)), Visibility::Hidden, ChildOf(inside))).id();
        let (crust, plum) = (kit.flat(materials, CRUST), kit.flat(materials, PLUM));
        commands.spawn((Mesh3d(meshes.add(Cylinder::new(0.165, 0.02).mesh().resolution(20).build())), MeshMaterial3d(pale.clone()), Transform::from_xyz(0.0, 0.01, 0.0), ChildOf(dish)));
        for k in 0..WHOLE {
            let turn = Transform::from_rotation(Quat::from_rotation_y(k as f32 * std::f32::consts::TAU / WHOLE as f32));
            let slice = commands.spawn((Pie { house, slice: k + 1 }, turn, Visibility::Inherited, ChildOf(dish))).id();
            for (paint, r, y, thick) in [(&plum, 0.145, 0.04, 0.04), (&crust, 0.152, 0.067, 0.014)] {
                commands.spawn((Mesh3d(meshes.add(wedge(r, thick))), MeshMaterial3d(paint.clone()), Transform::from_xyz(0.0, y, -0.004), ChildOf(slice)));
            }
        }
        // And a candle, for whoever is not supposed to be up.
        let spots = [at(Vec2::new(lay.counter.x + 0.33, -lay.half.y + 0.36), 0.935), at(lay.table + Vec2::new(0.17, -0.12), TABLE.y)];
        let candle = commands.spawn((Candle { spots }, Transform::from_translation(spots[0]), Visibility::Hidden, ChildOf(root))).id();
        let flame = materials.add(StandardMaterial { base_color: srgb(0xffd070), emissive: LinearRgba::rgb(14.0, 7.0, 1.6), ..default() });
        for (paint, r, long, y) in [(&iron, 0.055, 0.012, 0.006), (&pale, 0.02, 0.13, 0.075)] {
            commands.spawn((Mesh3d(meshes.add(Cylinder::new(r, long).mesh().resolution(12).build())), MeshMaterial3d(paint.clone()), NotShadowCaster, Transform::from_xyz(0.0, y, 0.0), ChildOf(candle)));
        }
        commands.spawn((Mesh3d(meshes.add(Capsule3d::new(0.009, 0.022))), MeshMaterial3d(flame), NotShadowCaster, Transform::from_xyz(0.0, 0.165, 0.0), ChildOf(candle)));
        commands.spawn((CandleLight, PointLight { color: Color::srgb(1.0, 0.66, 0.32), intensity: 0.0, range: 6.5, radius: 0.02, shadows_enabled: false, shadow_normal_bias: 1.0, ..default() }, Transform::from_xyz(0.0, 0.24, 0.0), ChildOf(candle)));
    }
    let mut hung: Vec<Vec2> = lay.tables().into_iter().map(|t| t.lerp(lay.rug, 0.3)).collect();
    if lay.public {
        hung.push(taproom::OVER_BAR[1]);
        // The one by whoever is telling a story throws their shadow.
        hung.swap(0, 1);
    }
    for (k, lamp) in hung.into_iter().enumerate() {
        commands.spawn((
            RoomLamp(k == 0),
            PointLight { color: Color::srgb(1.0, 0.8, 0.54), intensity: 0.0, range: 11.0, radius: 0.05, shadows_enabled: false, shadow_normal_bias: 1.0, ..default() },
            Transform::from_translation(at(lamp, TALL - 0.86)),
            ChildOf(root),
        ));
    }
    commands.entity(root).insert(Lived { house, glass, loft: loft.clone(), shade, reach: if lay.public { 14.0 } else { 11.0 }, was: None });
    loft
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (windows, pies, embers).in_set(crate::Stage::Surroundings));
}

/// Set out what there is of each pie.
fn embers(play: Res<crate::Play>, mut materials: ResMut<Assets<StandardMaterial>>, mut all: Query<&mut Ember>) {
    for mut ember in &mut all {
        let lit = play.game.hearths.lit.contains(&ember.house);
        if lit != ember.lit
            && let Some(paint) = materials.get_mut(&ember.paint)
        {
            (paint.base_color, paint.emissive) = if lit { (srgb(0xff8a3a), GLOW) } else { (srgb(0x1c1a19), LinearRgba::BLACK) };
            ember.lit = lit;
        }
    }
}

fn pies(play: Res<crate::Play>, mut all: Query<(&Pie, &mut Visibility)>, mut minute: Local<Option<i64>>) {
    let now = (play.game.clock / 60.0) as i64;
    if minute.replace(now) == Some(now) {
        return;
    }
    let raids = pantry::raids(&play.game.people, play.game.clock);
    for (part, mut seen) in &mut all {
        let left = pantry::pie(&raids, part.house, play.game.clock);
        let there = left.is_some_and(|n| part.slice <= n);
        seen.set_if_neq(if there { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// A room is lit while anybody is up in it, and drawn while the camera is
/// near enough to see in.
#[allow(clippy::type_complexity)]
fn windows(
    play: Res<crate::Play>,
    mut homes: Query<(Entity, &mut Lived, &GlobalTransform, &Children)>,
    mut insides: Query<&mut Visibility, With<Inside>>,
    mut lamps: Query<(&mut PointLight, &RoomLamp)>,
    mut candles: Query<(&Candle, &mut Transform, &mut Visibility, &Children), (Without<Inside>, Without<crate::MainCam>)>,
    mut flames: Query<&mut PointLight, (With<CandleLight>, Without<RoomLamp>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    cam: Single<&Transform, With<crate::MainCam>>,
) {
    let minute = play.game.minute_of_day();
    let dark = sun_height(minute) - play.game.sky.gloom() < DUSK;
    let late = !(NIGHT.1..NIGHT.0).contains(&minute);
    // One lamp at a time throws shadows: the one being looked at.
    let nearest = homes.iter().map(|(e, _, at, _)| (e, at.translation().distance(cam.translation))).min_by(|a, b| a.1.total_cmp(&b.1)).filter(|(_, d)| *d < THROWN).map(|(e, _)| e);
    for (e, mut home, at, children) in &mut homes {
        let away = at.translation().distance(cam.translation);
        let here = |up: bool| play.game.people.iter().any(|p| p.room.as_ref().is_some_and(|r| r.house == home.house && r.upstairs == up));
        // Somebody got out of bed by a noise does not bother with a candle.
        let cross = play.game.people.iter().any(|p| p.kept_up() && p.house == Some(home.house));
        let lit = dark && (!late || cross) && here(false);
        let loft = dark && !late && here(true);
        let candle = late && !lit && here(false);
        let clear = 1.0 - ((away - NEAR) / (FAR - NEAR)).clamp(0.0, 1.0);
        let now = (lit, loft, candle, (clear * 20.0).round() as u8);
        for child in children.iter() {
            if let Ok(mut seen) = insides.get_mut(child) {
                seen.set_if_neq(if away < FAR && (lit || candle || !dark || now.3 == 20) { Visibility::Inherited } else { Visibility::Hidden });
            }
            if let Ok((stick, mut place, mut seen, parts)) = candles.get_mut(child) {
                seen.set_if_neq(if candle && away < FAR { Visibility::Inherited } else { Visibility::Hidden });
                let cooking = play.game.people.iter().any(|p| p.after_pie() && p.room.as_ref().is_some_and(|r| r.house == home.house));
                let spot = stick.spots[!cooking as usize];
                if place.translation != spot {
                    place.translation = spot;
                }
                // Never quite steady, on the island's own clock so that it holds still when that does.
                let t = (play.game.clock / tango_core::game::TIME_RATE % 6283.0) as f32;
                let flicker = 1.0 + 0.07 * (t * 9.1).sin() + 0.05 * (t * 23.0 + home.house as f32).sin();
                for part in parts.iter() {
                    if let Ok(mut flame) = flames.get_mut(part) {
                        let (power, shadows) = (if candle { CANDLE * clear * flicker } else { 0.0 }, candle && nearest == Some(e));
                        if flame.intensity != power || flame.shadows_enabled != shadows {
                            flame.intensity = power;
                            flame.shadows_enabled = shadows;
                            flame.range = if shadows { 6.5 } else { 3.0 };
                        }
                    }
                }
            }
            if let Ok((mut lamp, first)) = lamps.get_mut(child) {
                let power = if lit { LAMP * clear } else { 0.0 };
                let shadows = lit && first.0 && nearest == Some(e);
                if lamp.intensity != power || lamp.shadows_enabled != shadows {
                    lamp.intensity = power;
                    lamp.shadows_enabled = shadows;
                    // Without shadows the walls would not hold it in.
                    lamp.range = if shadows { home.reach } else { 5.0 };
                }
            }
        }
        if home.was == Some(now) {
            continue;
        }
        home.was = Some(now);
        if let Some(glass) = materials.get_mut(&home.glass) {
            let murk = 1.0 - clear;
            let (tint, least, glow) = if lit { (0xffd890, 0.03, murk) } else if candle { (0xc98a4a, 0.04, 0.16 * murk) } else { (0x1c262e, if dark { 0.62 } else { 0.4 }, 0.0) };
            glass.base_color = srgb(tint).with_alpha(least + (1.0 - least) * murk);
            glass.emissive = LinearRgba::rgb(5.0, 3.0, 1.1) * glow;
        }
        if let Some(pane) = materials.get_mut(&home.loft) {
            pane.base_color = srgb(if loft { 0xffd890 } else { 0x26323c });
            pane.emissive = if loft { LinearRgba::rgb(2.6, 1.5, 0.5) } else { LinearRgba::BLACK };
        }
        if let Some(shade) = materials.get_mut(&home.shade) {
            shade.emissive = if lit { LinearRgba::rgb(3.2, 2.0, 0.8) } else { LinearRgba::BLACK };
        }
    }
}
