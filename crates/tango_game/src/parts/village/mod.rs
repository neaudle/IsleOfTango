// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The houses and what stands round them: painted board walls gone thin
//! in the weather, tin roofs, lean-tos, oil tanks, washing, crab pots and
//! the gear on the jetty. Everything is drawn from the world's obstacle
//! list, so each is as solid to the rover as it looks. A window is lit
//! only when whoever lives behind it is indoors and still up.

pub(crate) mod charger;
mod hall;
mod houses;
pub(crate) mod shape;
mod skin;

pub(crate) use shape::{Bag, pierced};

use crate::roadside::{board_image, board_width, face};
use crate::scene::srgb;
use crate::rest::{Settle, in_detail};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use shape::{Shape, Wall, edging, hull, roof, shell, window};
use skin::texture;
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, TAU};
use tango_core::game::{sun_height, DUSK};
use tango_core::people::Resident;
use tango_core::world::{Look, Obstacle, World};

/// Bare sheet, as it comes.
const SHEET: u32 = 0x8f989b;
const TRIM: u32 = 0xe9e4d6;
const BARE: u32 = 0x8f897c;
const CONCRETE: u32 = 0x77756f;
const IRON: u32 = 0x2a2c2e;
const TIMBER: u32 = 0x5b5046;
const CLOTHS: [u32; 6] = [0xe9e4d6, 0x9fb7c9, 0xc96a5a, 0xe3c66a, 0x6f8f7a, 0x394a63];

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Skin {
    /// Boards laid along the wall, each lapped over the one below.
    Boards,
    /// Boards stood on end.
    Planks,
    /// Corrugated sheet.
    Tin,
    /// Field stones, laid as they came.
    Stone,
}

/// Paints and sheet shared between buildings, and the lights that come on
/// when the day goes.
#[derive(Resource, Default)]
pub struct Kit {
    skins: HashMap<(Skin, u32, u8), Handle<StandardMaterial>>,
    flats: HashMap<u32, Handle<StandardMaterial>>,
    /// The lens of every lamp that burns from dusk to dawn.
    lens: Option<Handle<StandardMaterial>>,
    was: Option<bool>,
}

/// A light that burns from dusk to dawn, and how bright.
#[derive(Component)]
pub struct NightLight(f32);

/// What is alight in a fire barrel, and where the barrel stands.
#[derive(Component)]
pub struct Blaze(Vec2);

#[derive(Component)]
pub struct Flame {
    phase: f32,
    rest: Transform,
}

#[derive(Component)]
pub struct Hearthlight;

/// Something the wind keeps moving: washing on a line, or a boat on its mooring.
#[derive(Component)]
pub struct Sway {
    phase: f32,
    afloat: bool,
    rest: Transform,
}

impl Kit {
    pub(crate) fn flat(&mut self, materials: &mut Assets<StandardMaterial>, hex: u32) -> Handle<StandardMaterial> {
        self.flats
            .entry(hex)
            .or_insert_with(|| materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: 0.85, cull_mode: None, double_sided: true, ..default() }))
            .clone()
    }

    pub(crate) fn skin(&mut self, materials: &mut Assets<StandardMaterial>, images: &mut Assets<Image>, skin: Skin, hex: u32, wear: u8) -> Handle<StandardMaterial> {
        self.skins
            .entry((skin, hex, wear))
            .or_insert_with(|| {
                let image = images.add(texture(skin, hex, [0.05, 0.2, 0.36, 0.9][wear.min(3) as usize]));
                materials.add(StandardMaterial {
                    base_color_texture: Some(image),
                    perceptual_roughness: if skin == Skin::Tin { 0.6 } else { 0.92 },
                    cull_mode: None,
                    double_sided: true,
                    ..default()
                })
            })
            .clone()
    }

    fn lens(&mut self, materials: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
        self.lens.get_or_insert_with(|| materials.add(StandardMaterial { base_color: srgb(0x6a6250), ..default() })).clone()
    }
}

/// The paint on a shed's or a lean-to's upright boards.
pub fn plank_paint(world: &World, ob: &Obstacle) -> u32 {
    [BARE, 0x7d5a48, 0x5f6b63, 0x8c3a2d][(world.scatter(ob.centre.x as i32, ob.centre.z as i32, 501) * 4.0) as usize % 4]
}

/// Draws a building or one of the things that stand round it. Returns
/// false for anything else.
#[allow(clippy::too_many_arguments)]
pub fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, images: &mut Assets<Image>, world: &World, kit: &mut Kit, people: &[Resident], root: Entity, ob: &Obstacle) -> bool {
    let h = ob.half;
    let r = |salt: u32| world.scatter(ob.centre.x as i32, ob.centre.z as i32, 500 + salt);
    // The ground under its middle, in its own frame.
    let ground = world.height(ob.centre.x, ob.centre.z) - ob.centre.y;
    let mut bag = Bag::default();
    let v = Vec3::new;
    match ob.look {
        Look::Charger | Look::JettyCharger => {
            charger::build(commands, meshes, materials, kit, root, ob);
            return true;
        }
        Look::House => {
            houses::build(&mut houses::Shop { commands, meshes, materials, images, kit }, world, people, root, ob);
            return true;
        }
        // Drawn with the house it belongs to.
        Look::Porch => {}
        Look::Shed | Look::Leanto => {
            let lean = ob.look == Look::Leanto;
            let (top, floor) = (h.y, h.y - if lean { 2.0 } else { 2.2 });
            let walls = kit.skin(materials, images, Skin::Planks, plank_paint(world, ob), 2);
            let sheet = kit.skin(materials, images, Skin::Tin, SHEET, 2);
            let footing = kit.flat(materials, CONCRETE);
            let dark = kit.flat(materials, 0x3a342e);
            bag.block(&footing, v(h.x * 2.0 - 0.08, floor + h.y, h.z * 2.0 - 0.08), v(0.0, (floor - h.y) * 0.5, 0.0));
            let tile = Vec2::new(1.28, 2.56);
            if lean {
                // One slope, falling away from the house wall it leans on.
                let out = if ob.tint == 1 { 1.0 } else { -1.0 };
                let (hi, lo) = (top + 0.55, top - 0.05);
                bag.add(&walls, shell(h.x, h.z, floor - 0.1, lo, 0.0, tile), Transform::IDENTITY);
                let mut s = Shape::default();
                let (ix, ox, e) = (-out * h.x, out * (h.x + 0.3), h.z + 0.2);
                let down = Vec3::new(out * (h.x * 2.0 + 0.3), lo - hi - 0.08, 0.0).normalize();
                let quad = [v(ox, lo - 0.08, e), v(ox, lo - 0.08, -e), v(ix, hi, -e), v(ix, hi, e)];
                if out > 0.0 {
                    s.face(&quad, Vec3::Z, down, tile);
                } else {
                    s.face(&[quad[1], quad[0], quad[3], quad[2]], Vec3::Z, down, tile);
                }
                bag.add(&sheet, s.mesh(), Transform::IDENTITY);
                let mut ends = Shape::default();
                for z in [-h.z, h.z] {
                    ends.face(&[v(-out * h.x, lo, z), v(out * h.x, lo, z), v(-out * h.x, hi, z)], Vec3::X, Vec3::NEG_Y, tile);
                }
                bag.add(&walls, ends.mesh(), Transform::IDENTITY);
                bag.block(&dark, v(0.06, 1.7, 0.8), v(out * h.x, floor + 0.85, h.z * 0.3));
            } else {
                let rise = h.x * 0.45;
                bag.add(&walls, shell(h.x, h.z, floor - 0.1, top, rise, tile), Transform::IDENTITY);
                bag.add(&sheet, roof(h.x + 0.25, h.z + 0.3, top + rise + 0.02, rise / h.x), Transform::IDENTITY);
                bag.block(&dark, v(1.0, 1.8, 0.06), v(0.0, floor + 0.9, h.z));
            }
        }
        Look::Depot if ob.hollow() => {
            hall::build(&mut houses::Shop { commands, meshes, materials, images, kit }, world, root, ob);
            return true;
        }
        // Drawn with the hall they are part of.
        Look::Wall | Look::Vault => {}
        Look::Workbench => {
            hall::bench(&mut houses::Shop { commands, meshes, materials, images, kit }, root, ob);
            return true;
        }
        Look::Shelf => {
            hall::rack(&mut houses::Shop { commands, meshes, materials, images, kit }, root, ob);
            return true;
        }
        Look::Depot => {
            let (top, floor) = (h.y, h.y - 4.0);
            let mill = ob.tint == tango_core::island::STAVEWICK_MILL;
            let walls = kit.skin(materials, images, Skin::Planks, if mill { 0xa98a5e } else { 0x4b4038 }, if mill { 2 } else { 0 });
            let sheet = kit.skin(materials, images, Skin::Tin, if mill { 0x3b4a44 } else { 0x8c3a2d }, 1);
            let trim = kit.flat(materials, TRIM);
            let footing = kit.flat(materials, CONCRETE);
            let dark = kit.flat(materials, 0x23262b);
            let glass = kit.flat(materials, 0x26323c);
            let rise = h.x * 0.55;
            bag.block(&footing, v(h.x * 2.0 + 0.1, floor + h.y + 0.5, h.z * 2.0 + 0.1), v(0.0, (floor - h.y) * 0.5 + 0.2, 0.0));
            bag.add(&walls, shell(h.x, h.z, floor + 0.4, top, rise, Vec2::new(1.28, 2.56)), Transform::IDENTITY);
            let (a, b) = (h.x + 0.4, h.z + 0.45);
            bag.add(&sheet, roof(a, b, top + rise + 0.02, rise / h.x), Transform::IDENTITY);
            edging(&mut bag, &trim, a, b, top + rise + 0.02, rise / h.x);
            // The big door, its frame, and the name over it.
            bag.block(&trim, v(3.7, 3.15, 0.06), v(0.0, floor + 1.57, h.z));
            bag.block(&dark, v(3.4, 3.0, 0.1), v(0.0, floor + 1.5, h.z));
            for sx in [-1.0, 1.0] {
                for k in [-0.55, 0.0, 0.55] {
                    window(&mut bag, &trim, &glass, None, Wall::Side(sx * h.x), k * h.z, floor + 3.0, 0.9, 0.6);
                }
            }
            let text = if mill { "STAVEWICK TIMBER" } else { "RAMSFOLD WOOL" };
            let (wide, tall) = (board_width(text) as f32 * 0.034, 13.0 * 0.034);
            let board = materials.add(StandardMaterial { base_color_texture: Some(images.add(board_image(text, 0xe9e4d6, 0x243b53))), perceptual_roughness: 0.85, ..default() });
            commands.spawn((Mesh3d(meshes.add(face(-wide * 0.5, wide * 0.5, tall, 0.0, false))), MeshMaterial3d(board), Transform::from_xyz(0.0, floor + 3.55, h.z + 0.04), ChildOf(root)));
            // A lamp over the door.
            let lens = kit.lens(materials);
            bag.block(&dark, v(0.3, 0.08, 0.5), v(0.0, floor + 4.0, h.z + 0.25));
            bag.block(&lens, v(0.2, 0.05, 0.24), v(0.0, floor + 3.94, h.z + 0.36));
            commands.spawn((NightLight(170_000.0), PointLight { color: Color::srgb(1.0, 0.84, 0.62), intensity: 0.0, range: 18.0, shadows_enabled: false, ..default() }, Transform::from_xyz(0.0, floor + 3.7, h.z + 0.9), ChildOf(root)));
        }
        Look::Tank => {
            let body = kit.skin(materials, images, Skin::Tin, [0x6f8f7a, 0x9a4a3a, 0xcfd2cc, 0x4f6f8f][ob.tint as usize % 4], 2);
            let wood = kit.flat(materials, TIMBER);
            let iron = kit.flat(materials, IRON);
            let rad = h.z * 0.86;
            let axle = h.y - rad - 0.04;
            bag.round(&body, rad, h.x * 1.8, Transform::from_xyz(0.0, axle, 0.0).with_rotation(Quat::from_rotation_z(FRAC_PI_2)));
            for sx in [-0.55, 0.55] {
                let tall = (axle - rad * 0.6 - ground).max(0.1) + 0.3;
                bag.block(&wood, v(0.12, tall, h.z * 2.0), v(sx * h.x, axle - rad * 0.6 - tall * 0.5 + 0.02, 0.0));
            }
            bag.round(&iron, 0.05, 0.12, Transform::from_xyz(h.x * 0.4, axle + rad + 0.04, 0.0));
            bag.round(&iron, 0.015, axle + rad - ground, Transform::from_xyz(-h.x * 0.8, (axle + rad + ground) * 0.5, h.z * 0.5));
        }
        Look::Pots => {
            // Steel frames and black netting, with the rope and a buoy thrown on top.
            let net = kit.flat(materials, 0x26302f);
            let frame = kit.flat(materials, 0x6f756d);
            let layers = ((h.y - ground) / 0.3).round().max(1.0) as i32;
            let size = h.x.min(h.z) * 1.5;
            for k in 0..layers {
                let turn = Quat::from_rotation_y((r(10 + k as u32) - 0.5) * 0.5);
                let y = ground + 0.15 + k as f32 * 0.3;
                let shift = v((r(20 + k as u32) - 0.5) * 0.12, 0.0, (r(30 + k as u32) - 0.5) * 0.12);
                bag.turned(&net, v(size, 0.24, size), Transform::from_translation(shift + Vec3::Y * y).with_rotation(turn));
                for dy in [-0.13, 0.13] {
                    bag.turned(&frame, v(size + 0.04, 0.03, size + 0.04), Transform::from_translation(shift + Vec3::Y * (y + dy)).with_rotation(turn));
                }
            }
            let top = ground + layers as f32 * 0.3;
            let rope = kit.flat(materials, [0xd9772b, 0x2f6fa8, 0xcfc39a][ob.tint as usize % 3]);
            bag.add(&rope, Torus::new(0.1, 0.17).mesh().minor_resolution(6).major_resolution(12).build(), Transform::from_xyz(0.1, top + 0.04, -0.05));
            let buoy = kit.flat(materials, 0xe2622b);
            bag.add(&buoy, Sphere::new(0.13).mesh().ico(1).unwrap(), Transform::from_xyz(-0.18, top + 0.12, 0.14));
        }
        Look::Woodpile => {
            let logs = kit.flat(materials, 0x8a6a4a);
            let ends = kit.flat(materials, 0xb9976a);
            let rows = ((h.y - ground) / 0.17).floor().max(1.0) as i32;
            let per = (h.z * 2.0 / 0.19).floor() as i32;
            for row in 0..rows {
                for k in 0..per {
                    let jig = (r(40 + (row * 31 + k) as u32) - 0.5) * 0.05;
                    let z = -h.z + 0.1 + (k as f32 + 0.5 * (row % 2) as f32) * 0.19;
                    if z > h.z - 0.08 {
                        continue;
                    }
                    let at = Transform::from_xyz(jig, ground + 0.09 + row as f32 * 0.165, z).with_rotation(Quat::from_rotation_z(FRAC_PI_2));
                    bag.round(if (row + k) % 3 == 0 { &ends } else { &logs }, 0.09, h.x * 2.0, at);
                }
            }
        }
        Look::Barrel => {
            let blue = ob.tint % 2 == 0;
            let body = if blue { kit.flat(materials, 0x2f5f8f) } else { kit.skin(materials, images, Skin::Tin, 0x7a3b2e, 2) };
            let hoop = kit.flat(materials, if blue { 0x254b70 } else { IRON });
            let tall = h.y - ground;
            bag.round(&body, h.x * 0.92, tall, Transform::from_xyz(0.0, ground + tall * 0.5, 0.0));
            for t in [0.3, 0.7, 1.0] {
                bag.round(&hoop, h.x * 0.96, 0.03, Transform::from_xyz(0.0, ground + tall * t - 0.015, 0.0));
            }
        }
        Look::Line => {
            let wood = kit.flat(materials, TIMBER);
            let cord = kit.flat(materials, 0xd8d2c4);
            let tall = h.y - ground;
            for sx in [-1.0, 1.0] {
                bag.block(&wood, v(0.08, tall, 0.08), v(sx * h.x, ground + tall * 0.5, 0.0));
                bag.block(&wood, v(0.06, 0.06, 0.7), v(sx * h.x, h.y - 0.06, 0.0));
            }
            bag.block(&cord, v(h.x * 2.0, 0.012, 0.012), v(0.0, h.y - 0.1, 0.0));
            // What is out to dry today.
            let mut x = -h.x + 0.35;
            let mut k = 0;
            while x < h.x - 0.5 {
                let (wide, drop) = (0.35 + r(50 + k) * 0.5, 0.4 + r(60 + k) * 0.55);
                if r(70 + k) < 0.75 {
                    let cloth = kit.flat(materials, CLOTHS[(r(80 + k) * CLOTHS.len() as f32) as usize % CLOTHS.len()]);
                    let mesh = Mesh::from(Cuboid::new(wide, drop, 0.012)).transformed_by(Transform::from_xyz(0.0, -drop * 0.5, 0.0));
                    let rest = Transform::from_xyz(x + wide * 0.5, h.y - 0.1, 0.0);
                    commands.spawn((Sway { phase: r(90 + k) * TAU, afloat: false, rest }, Mesh3d(meshes.add(mesh)), MeshMaterial3d(cloth), rest, ChildOf(root)));
                }
                x += wide + 0.08;
                k += 1;
            }
        }
        Look::DryRack => {
            // Two trestles, three rails, and split fish hung over them in pairs.
            let wood = kit.flat(materials, 0x8f8676);
            let fish = kit.flat(materials, 0xb5593a);
            let pale = kit.flat(materials, 0xd28a5c);
            let tall = h.y - ground;
            for sz in [-1.0, 1.0] {
                for sx in [-1.0, 1.0] {
                    let at = Transform::from_xyz(sx * h.x * 0.7, ground + tall * 0.5, sz * (h.z - 0.1)).with_rotation(Quat::from_rotation_z(sx * 0.12));
                    bag.turned(&wood, v(0.07, tall, 0.07), at);
                }
            }
            for (n, t) in [1.0, 0.72, 0.44].into_iter().enumerate() {
                let y = ground + tall * t - 0.04;
                bag.block(&wood, v(0.05, 0.05, h.z * 2.0), v(0.0, y, 0.0));
                let count = (h.z * 2.0 / 0.2) as i32 - 1;
                for k in 0..count {
                    if r(100 + (n as i32 * 40 + k) as u32) < 0.2 {
                        continue;
                    }
                    let z = -h.z + 0.25 + k as f32 * 0.2;
                    for side in [-1.0, 1.0] {
                        bag.turned(if (k + n as i32) % 2 == 0 { &fish } else { &pale }, v(0.012, 0.24, 0.1), Transform::from_xyz(side * 0.045, y - 0.13, z).with_rotation(Quat::from_rotation_z(side * 0.16)));
                    }
                }
            }
        }
        Look::Dinghy | Look::Boat => {
            let afloat = ob.look == Look::Boat;
            let paint = kit.flat(materials, [0xcfd2cc, 0x2f6fa8, 0xa63b30, 0x3b8a5a, 0xdba628][(ob.tint as usize + afloat as usize * 2) % 5]);
            let wood = kit.flat(materials, 0x8a6a45);
            if afloat {
                // Riding on the water, rocking a little.
                let inner = commands.spawn((Sway { phase: r(1) * TAU, afloat: true, rest: Transform::IDENTITY }, Transform::IDENTITY, Visibility::Visible, ChildOf(root))).id();
                bag.add(&paint, hull(h), Transform::from_xyz(0.0, h.y * 0.6, 0.0));
                for z in [-h.z * 0.3, h.z * 0.3] {
                    bag.block(&wood, v(h.x * 1.8, 0.035, 0.24), v(0.0, h.y * 0.6 - 0.16, z));
                }
                let iron = kit.flat(materials, IRON);
                bag.block(&iron, v(0.22, 0.34, 0.26), v(0.0, h.y * 0.6 + 0.12, h.z + 0.08));
                bag.block(&iron, v(0.06, 0.6, 0.06), v(0.0, h.y * 0.6 - 0.3, h.z + 0.12));
                let cord = kit.flat(materials, 0xcfc39a);
                bag.turned(&cord, v(0.02, 0.02, 2.2), Transform::from_xyz(0.0, h.y * 0.6 - 0.35, -h.z - 0.9).with_rotation(Quat::from_rotation_x(-0.5)));
                bag.spawn(commands, meshes, inner);
                return true;
            }
            // Keel up on the grass, with a couple of chocks under the gunwale.
            let over = Transform::from_xyz(0.0, ground + 0.08, 0.0).with_rotation(Quat::from_rotation_z(std::f32::consts::PI));
            bag.add(&paint, hull(Vec3::new(h.x, 0.34, h.z)), over);
            bag.block(&wood, v(0.05, 0.05, h.z * 1.7), v(0.0, ground + 0.52, 0.0));
            for z in [-h.z * 0.5, h.z * 0.5] {
                bag.block(&wood, v(h.x * 2.2, 0.08, 0.1), v(0.0, ground + 0.04, z));
            }
        }
        Look::StreetLamp => {
            // A pole with an arm out over the road and a lamp under a tin shade.
            let wood = kit.flat(materials, TIMBER);
            let iron = kit.flat(materials, IRON);
            let lens = kit.lens(materials);
            bag.round(&wood, 0.075, h.y * 2.0, Transform::IDENTITY);
            bag.block(&iron, v(0.05, 0.05, 1.0), v(0.0, h.y - 0.25, 0.45));
            bag.turned(&iron, v(0.04, 0.04, 0.7), Transform::from_xyz(0.0, h.y - 0.5, 0.3).with_rotation(Quat::from_rotation_x(0.75)));
            bag.block(&iron, v(0.3, 0.06, 0.4), v(0.0, h.y - 0.3, 0.92));
            bag.block(&lens, v(0.2, 0.05, 0.28), v(0.0, h.y - 0.35, 0.92));
            commands.spawn((NightLight(240_000.0), PointLight { color: Color::srgb(1.0, 0.84, 0.62), intensity: 0.0, range: 20.0, shadows_enabled: false, ..default() }, Transform::from_xyz(0.0, h.y - 0.6, 0.92), ChildOf(root)));
        }
        Look::Brazier => {
            // Half an oil drum on bricks, holed for the draught, and what
            // burns in it while somebody is there to burn it for.
            let rust = kit.flat(materials, 0x6e4632);
            let dark = kit.flat(materials, 0x1d1a18);
            let brick = kit.flat(materials, 0x8a5a48);
            let log = kit.flat(materials, 0x5a4634);
            for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                bag.block(&brick, v(0.2, 0.1, 0.12), v(sx * 0.17, ground + 0.05, sz * 0.17));
            }
            let (foot, rim) = (ground + 0.1, h.y);
            bag.round(&rust, h.x * 0.95, rim - foot, Transform::from_xyz(0.0, (rim + foot) * 0.5, 0.0));
            for y in [foot + 0.02, (foot + rim) * 0.5, rim - 0.02] {
                bag.round(&rust, h.x, 0.035, Transform::from_xyz(0.0, y, 0.0));
            }
            bag.round(&dark, h.x * 0.86, 0.02, Transform::from_xyz(0.0, rim + 0.002, 0.0));
            for k in 0..4 {
                let turn = Quat::from_rotation_y(k as f32 * 0.9 + 0.3) * Quat::from_rotation_z(0.5);
                bag.turned(&log, v(0.42, 0.07, 0.07), Transform::from_xyz(0.0, rim + 0.05, 0.0).with_rotation(turn));
            }
            let blaze = commands.spawn((Blaze(ob.centre.xz()), Transform::from_xyz(0.0, rim, 0.0), Visibility::Hidden, ChildOf(root))).id();
            let mut glow = |hex: u32, power: LinearRgba| materials.add(StandardMaterial { base_color: srgb(hex), emissive: power, unlit: false, ..default() });
            let (outer, inner, coals) = (glow(0xff7a22, LinearRgba::rgb(1.9, 0.36, 0.02)), glow(0xffb040, LinearRgba::rgb(2.6, 0.95, 0.08)), glow(0xc03a10, LinearRgba::rgb(2.0, 0.25, 0.02)));
            // The holes low in the drum show the coals behind them.
            for k in 0..10 {
                let a = k as f32 * TAU / 10.0;
                let at = Transform::from_xyz(a.sin() * h.x * 0.955, foot - rim + 0.16, a.cos() * h.x * 0.955).with_rotation(Quat::from_rotation_y(a));
                commands.spawn((Mesh3d(meshes.add(Cuboid::new(0.045, 0.045, 0.012))), MeshMaterial3d(coals.clone()), at, NotShadowCaster, ChildOf(blaze)));
            }
            for k in 0..7 {
                let a = k as f32 * 2.4;
                let out = if k == 0 { 0.0 } else { 0.05 + 0.1 * r(20 + k) };
                let (wide, tall) = (0.1 - 0.05 * out / 0.15, 0.62 - 1.9 * out);
                let rest = Transform::from_xyz(a.sin() * out, 0.02, a.cos() * out);
                let tongue = |s: f32| Mesh::from(Cone::new(wide * s, tall * s)).translated_by(Vec3::Y * tall * s * 0.5);
                let flame = commands.spawn((Flame { phase: k as f32 * 1.7, rest }, rest, Visibility::Inherited, ChildOf(blaze))).id();
                commands.spawn((Mesh3d(meshes.add(tongue(1.0))), MeshMaterial3d(if k % 2 == 0 { inner.clone() } else { outer.clone() }), Transform::IDENTITY, NotShadowCaster, ChildOf(flame)));
            }
            commands.spawn((Hearthlight, PointLight { color: Color::srgb(1.0, 0.56, 0.24), intensity: 0.0, range: 13.0, shadows_enabled: false, ..default() }, Transform::from_xyz(0.0, 0.55, 0.0), ChildOf(blaze)));
        }
        Look::Bollard => {
            let iron = kit.flat(materials, IRON);
            bag.round(&iron, h.x * 0.8, h.y * 2.0, Transform::IDENTITY);
            bag.round(&iron, h.x * 1.25, 0.07, Transform::from_xyz(0.0, h.y - 0.035, 0.0));
        }
        Look::Pile => {
            let tar = kit.flat(materials, 0x4a3f35);
            let cap = kit.flat(materials, 0x7b6f5f);
            bag.round(&tar, h.x * 0.95, h.y * 2.0 + 2.4, Transform::from_xyz(0.0, -1.2, 0.0).with_rotation(Quat::from_rotation_y(ob.tint as f32)));
            bag.round(&cap, h.x, 0.05, Transform::from_xyz(0.0, h.y, 0.0));
        }
        _ => return false,
    }
    bag.spawn(commands, meshes, root);
    true
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (lights, breeze, fires).in_set(crate::Stage::Surroundings));
}

/// Lamps come on at dusk. The windows see to themselves, in `rooms_view`.
fn lights(play: Res<crate::Play>, mut kit: ResMut<Kit>, mut lamps: Query<(&NightLight, &mut PointLight)>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let minute = play.game.minute_of_day();
    // Fog and heavy rain bring them on in the daytime too.
    let dark = sun_height(minute) - play.game.sky.gloom() < DUSK;
    if kit.was != Some(dark) {
        kit.was = Some(dark);
        for (lamp, mut light) in &mut lamps {
            light.intensity = if dark { lamp.0 } else { 0.0 };
        }
        if let Some(lens) = kit.lens.as_ref().and_then(|h| materials.get_mut(h)) {
            lens.base_color = srgb(if dark { 0xffe2a8 } else { 0x6a6250 });
            lens.emissive = if dark { LinearRgba::rgb(9.0, 5.6, 2.2) } else { LinearRgba::BLACK };
        }
    }
}

/// A fire burns for as long as there is somebody round it. The flames lean
/// with the wind, and the light of it only tells once the day is going.
#[allow(clippy::type_complexity)]
fn fires(
    time: Res<Time>,
    play: Res<crate::Play>,
    mut blazes: Query<(&Blaze, &mut Visibility)>,
    mut flames: Query<(&Flame, &mut Transform)>,
    mut lights: Query<&mut PointLight, With<Hearthlight>>,
) {
    let mut any = false;
    for (blaze, mut seen) in &mut blazes {
        let lit = play.game.people.iter().any(|p| tango_core::inspect::at_fire(p, blaze.0));
        any |= lit;
        seen.set_if_neq(if lit { Visibility::Inherited } else { Visibility::Hidden });
    }
    if !any {
        return;
    }
    let t = time.elapsed_secs();
    let wind = play.game.sky.wind;
    for (flame, mut at) in &mut flames {
        let lick = 0.78 + 0.2 * (t * 7.0 + flame.phase).sin() + 0.12 * (t * 13.0 + flame.phase * 2.3).sin();
        let lean = Quat::from_rotation_x(0.05 * wind.length().min(6.0) + 0.1 * (t * 5.0 + flame.phase).sin()) * Quat::from_rotation_z(0.12 * (t * 4.1 + flame.phase * 1.9).sin());
        at.settle(flame.rest * Transform::from_rotation(lean).with_scale(Vec3::new(1.0, lick, 1.0)));
    }
    let dark = 1.0 - ((sun_height(play.game.minute_of_day()) - play.game.sky.gloom()) / 0.35).clamp(0.0, 0.92);
    for mut light in &mut lights {
        light.intensity = 130_000.0 * dark * (0.9 + 0.07 * (t * 9.0).sin() + 0.05 * (t * 14.3).sin());
    }
}

/// Washing lifts and falls on the line; boats rock on their moorings.
pub fn breeze(
    time: Res<Time>,
    play: Res<crate::Play>,
    mut things: Query<(&Sway, &mut Transform, &GlobalTransform)>,
    cam: Single<(&Transform, &Projection), (With<crate::MainCam>, Without<Sway>)>,
) {
    let everything = play.cam == crate::CamMode::Cinema || play.shot.is_some();
    let t = time.elapsed_secs();
    // A stiff wind stands the washing out from the line and works the boats.
    let blow = (play.game.sky.wind.length() / 5.5).clamp(0.25, 2.2);
    for (sway, mut at, place) in &mut things {
        // A shirt across the bay hangs still for all anyone can tell.
        if !everything && !in_detail(cam.0, cam.1, place.translation(), if sway.afloat { 12.0 } else { 3.0 }) {
            continue;
        }
        let to = if sway.afloat {
            let roll = (t * 0.9 + sway.phase).sin() * 0.05 * blow;
            let pitch = (t * 0.6 + sway.phase * 1.7).sin() * 0.025 * blow;
            // Up and down with the tide, as far as its mooring lets it.
            Transform::from_xyz(0.0, play.game.world.tide() + (t * 0.7 + sway.phase).sin() * 0.035 * blow, 0.0).with_rotation(Quat::from_rotation_z(roll) * Quat::from_rotation_x(pitch))
        } else {
            let quick = 0.7 + 0.3 * blow;
            let lift = (0.22 + 0.16 * (t * 1.7 * quick + sway.phase).sin() + 0.06 * (t * 4.3 * quick + sway.phase * 2.0).sin()) * blow;
            sway.rest * Transform::from_rotation(Quat::from_rotation_x(lift))
        };
        at.settle(to);
    }
}
