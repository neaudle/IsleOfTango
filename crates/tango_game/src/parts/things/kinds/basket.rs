// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A picking basket of split willow: a round woven tub, a hoop to carry it by
//! and a strip of somebody's old coat wound round the grip. The berries stand
//! as high in it as there are any.

use super::*;
use crate::wild::{Batch, blend, hex};
use std::f32::consts::{PI, TAU};
use tango_core::berries::{HEAPED, inside};

pub struct View;

/// What is in one of them.
#[derive(Component)]
struct Fill(usize);

const ROWS: usize = 7;
const STAKES: usize = 22;

/// In and out of the stakes, one row the other way to the next.
fn weave(half: Vec3) -> Mesh {
    let mut batch = Batch::default();
    let (pale, dark) = (hex(0xc99f63), hex(0x8b6236));
    let wide = |v: f32| half.x * (0.74 + 0.22 * v);
    // Round a wall `inner` of the way in, seen from that side.
    let mut wall = |inner: f32, sign: f32| {
        for row in 0..ROWS {
            for k in 0..STAKES * 2 {
                let bulge = if (row + k / 2) % 2 == 0 { 0.006 } else { -0.003 };
                let v = |up: f32| (row as f32 + up) / ROWS as f32;
                let point = |k: usize, up: f32, out: f32| {
                    let way = Vec2::from_angle(k as f32 / (STAKES * 2) as f32 * TAU);
                    let r = wide(v(up)) * inner + out;
                    Vec3::new(way.x * r, -half.y + v(up) * half.y * 2.0, way.y * r)
                };
                let out = (point(k, 0.5, 0.0) + point(k + 1, 0.5, 0.0)).with_y(0.0).normalize() * sign;
                let tone = blend(dark, pale, 0.45 + 0.4 * ((row * 5 + k / 2 * 3) % 7) as f32 / 7.0 + if bulge > 0.0 { 0.15 } else { -0.25 });
                // Each withy is round: light on top, dark where it goes under.
                for (low, high, a, b) in [(0.0, 0.55, 0.62, 1.0), (0.55, 1.0, 1.0, 0.72)] {
                    let (ra, rb) = (if low == 0.0 { 0.0 } else { bulge + 0.003 }, if high == 1.0 { 0.0 } else { bulge + 0.003 });
                    let q = [(point(k, low, ra), a), (point(k + 1, low, ra), a), (point(k + 1, high, rb), b), (point(k, high, rb), b)];
                    for i in [0, 1, 2, 0, 2, 3] {
                        batch.put(q[i].0, out + Vec3::Y * (high - 0.6), tone.map(|c| c * q[i].1));
                    }
                }
            }
        }
    };
    wall(1.0, 1.0);
    wall(0.93, -1.0);
    batch.mesh()
}

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        const COATS: [u32; 6] = [0xc8432f, 0x2f7a78, 0xd9a13b, 0x5a6fa8, 0x8a4b6a, 0x6f8f4a];
        let h = thing.half;
        let withy = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.85, cull_mode: None, ..default() });
        part(commands, meshes, root, weave(h), withy, Transform::IDENTITY);
        let wood = paint(materials, 0x9a6f3f, 0.8);
        part(commands, meshes, root, Mesh::from(Cylinder::new(h.x * 0.74, 0.012)), paint(materials, 0x6f4d2a, 0.9), Transform::from_xyz(0.0, -h.y + 0.006, 0.0));
        part(commands, meshes, root, Mesh::from(Torus { minor_radius: 0.009, major_radius: h.x * 0.95 }), wood.clone(), Transform::from_xyz(0.0, h.y, 0.0));
        // Taller than it is wide, across from side to side.
        let hoop = Torus { minor_radius: 0.008, major_radius: h.x * 0.95 }.mesh().angle_range(0.0..=PI).build();
        part(commands, meshes, root, hoop, wood, Transform::from_xyz(0.0, h.y, 0.0).with_rotation(Quat::from_rotation_x(-PI * 0.5)).with_scale(Vec3::new(1.0, 1.0, 1.15)));
        let coat = COATS[thing.tag.bytes().last().map_or(0, usize::from) % COATS.len()];
        let top = h.y + h.x * 0.95 * 1.15;
        part(commands, meshes, root, Mesh::from(Capsule3d::new(0.014, 0.075)), paint(materials, coat, 0.9), Transform::from_xyz(0.0, top - 0.002, 0.0).with_rotation(Quat::from_rotation_z(PI * 0.5)));
        let juicy = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.32, reflectance: 0.5, ..default() });
        let fill = commands.spawn((Fill(thing.index), Mesh3d(meshes.add(crate::berry_view::heap(120, h.x * 0.86, 0.045))), MeshMaterial3d(juicy), Transform::default(), Visibility::Hidden)).id();
        commands.entity(root).add_child(fill);
    }

    fn plugin(app: &mut App) {
        app.add_systems(Update, fill.in_set(crate::Stage::Show));
    }
}

fn fill(play: Res<crate::Play>, mut fills: Query<(&Fill, &mut Transform, &mut Visibility)>) {
    for (f, mut t, mut seen) in &mut fills {
        let Some(it) = play.game.items.get(f.0) else { continue };
        let full = (inside(it) / HEAPED).clamp(0.0, 1.0);
        seen.set_if_neq(if full > 0.004 { Visibility::Inherited } else { Visibility::Hidden });
        // Narrower at the bottom, and only heaped once it is up to the brim.
        let wide = 0.78 + 0.22 * full;
        t.settle(Transform::from_xyz(0.0, -it.half.y + 0.02 + (it.half.y * 2.0 - 0.02) * full, 0.0).with_scale(Vec3::new(wide, 0.35 + 0.65 * full, wide)));
    }
}
