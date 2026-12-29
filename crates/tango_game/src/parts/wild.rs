// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What nobody built: rock, willow and the low growth on the turf. Rocks and
//! thickets are drawn from the same obstacle list the rover collides with,
//! so the boulder on screen is the boulder under the wheel. They are
//! gathered into one mesh per 256 m square, so a whole hillside costs a
//! handful of draws. The low growth is only shaped here. `turf` grows it
//! round the camera and keeps it moving.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::collections::HashMap;
use tango_core::island;
use tango_core::world::{Growth, Look, Obstacle, Tuft, World};

pub const CHUNK: f32 = 256.0;

#[derive(Default)]
struct Batch {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colours: Vec<[f32; 4]>,
    /// The plant being drawn, and for every corner what `turf.wgsl` wants to
    /// know of it: height above the root and the plant's own number, then
    /// where the root is. Rocks have none.
    root: Option<Root>,
    own: Vec<[f32; 2]>,
    roots: Vec<[f32; 2]>,
}

#[derive(Clone, Copy)]
struct Root {
    at: Vec3,
    own: f32,
    /// How readily it gives, where a blade of grass is 1.
    limp: f32,
}

pub fn lin(c: [f32; 3]) -> [f32; 4] {
    [c[0].max(0.0).powf(2.2), c[1].max(0.0).powf(2.2), c[2].max(0.0).powf(2.2), 1.0]
}

pub fn blend(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

pub fn hex(c: u32) -> [f32; 3] {
    [(c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0]
}

impl Batch {
    /// One flat triangle. `soft` leans its shading towards the sky, the way
    /// grass takes the light of the ground it grows on.
    fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, colour: [f32; 3], soft: f32) -> Vec3 {
        let mut n = (b - a).cross(c - a).normalize_or_zero();
        if n.y < 0.0 && soft > 0.0 {
            n = -n;
        }
        let shade = n.lerp(Vec3::Y, soft).normalize_or_zero();
        for p in [a, b, c] {
            self.positions.push(p.to_array());
            self.normals.push(shade.to_array());
            let mut colour = lin(colour);
            if let Some(root) = self.root {
                self.own.push([p.y - root.at.y, root.own]);
                self.roots.push([root.at.x, root.at.z]);
                colour[3] = root.limp;
            }
            self.colours.push(colour);
        }
        n
    }

    fn mesh(self) -> Mesh {
        let n = self.positions.len() as u32;
        let rooted = self.root.is_some();
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colours)
            .with_inserted_indices(Indices::U32((0..n).collect()));
        if !rooted {
            return mesh;
        }
        mesh.with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.own).with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.roots)
    }
}

/// A twenty-sided ball, and the same with every face split in four.
pub struct Ball {
    pub points: Vec<Vec3>,
    pub faces: Vec<[usize; 3]>,
}

pub fn ball(split: bool) -> Ball {
    let t = (1.0 + 5f32.sqrt()) / 2.0;
    let mut points: Vec<Vec3> = [
        (-1.0, t, 0.0),
        (1.0, t, 0.0),
        (-1.0, -t, 0.0),
        (1.0, -t, 0.0),
        (0.0, -1.0, t),
        (0.0, 1.0, t),
        (0.0, -1.0, -t),
        (0.0, 1.0, -t),
        (t, 0.0, -1.0),
        (t, 0.0, 1.0),
        (-t, 0.0, -1.0),
        (-t, 0.0, 1.0),
    ]
    .iter()
    .map(|&(x, y, z)| Vec3::new(x, y, z).normalize())
    .collect();
    let mut faces: Vec<[usize; 3]> = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    if split {
        let mut mids: HashMap<(usize, usize), usize> = HashMap::new();
        let mut mid = |a: usize, b: usize, points: &mut Vec<Vec3>| {
            *mids.entry((a.min(b), a.max(b))).or_insert_with(|| {
                points.push(((points[a] + points[b]) * 0.5).normalize());
                points.len() - 1
            })
        };
        let mut next = Vec::with_capacity(80);
        for [a, b, c] in faces {
            let (ab, bc, ca) = (mid(a, b, &mut points), mid(b, c, &mut points), mid(c, a, &mut points));
            next.extend([[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
        }
        faces = next;
    }
    Ball { points, faces }
}

fn rock(batch: &mut Batch, world: &World, id: i32, ob: &Obstacle, shape: &Ball) {
    let r = |k: i32, salt: u32| world.scatter(k, id, salt);
    let t = ob.tint as f32 / 255.0;
    // Dark basalt, greyer where it has weathered.
    let stone = blend(hex(0x424247), hex(0x66655f), t);
    let moss = blend(hex(0x4d5a33), hex(0x77764a), r(99, 211));
    let points: Vec<Vec3> = shape
        .points
        .iter()
        .enumerate()
        .map(|(k, v)| {
            let lump = 1.0 + 0.36 * (r(k as i32, 210) - 0.5);
            // A flatter, broader foot than crown, the way a stone beds in.
            let v = Vec3::new(v.x, if v.y < 0.0 { v.y * 0.8 } else { v.y }, v.z) * lump * 1.2;
            ob.centre + ob.dir_to_world(v * ob.half)
        })
        .collect();
    for (k, f) in shape.faces.iter().enumerate() {
        let (a, b, c) = (points[f[0]], points[f[1]], points[f[2]]);
        let n = (b - a).cross(c - a).normalize_or_zero();
        let vary = 0.88 + 0.24 * r(k as i32, 212);
        let mut colour = stone.map(|v| v * vary);
        if n.y > 0.5 {
            colour = blend(colour, moss, (n.y - 0.5) * r(k as i32, 213) * (0.4 + 0.6 * (1.0 - t)));
        }
        batch.tri(a, b, c, colour, 0.0);
    }
}

fn willow(batch: &mut Batch, world: &World, id: i32, ob: &Obstacle, shape: &Ball) {
    let r = |k: i32, salt: u32| world.scatter(k, id, salt);
    let t = ob.tint as f32 / 255.0;
    let leaf = blend(hex(0x3c4c2b), hex(0x5d6e38), t);
    let foot = ob.centre.y - ob.half.y * 0.8;
    for lump in 0..6 {
        let l = lump * 16;
        let size = 0.42 + 0.3 * r(l, 220);
        let middle = Vec3::new((r(l, 221) - 0.5) * 1.15, -0.35 + 0.95 * r(l, 222), (r(l, 223) - 0.5) * 1.15);
        let points: Vec<Vec3> = shape
            .points
            .iter()
            .enumerate()
            .map(|(k, v)| {
                let v = (middle + *v * size * (0.85 + 0.4 * r(l + k as i32, 224)) * Vec3::new(1.0, 0.8, 1.0)) * ob.half;
                let mut p = ob.centre + ob.dir_to_world(v);
                // Years of westerlies: the crown lies over to the east.
                let up = (p.y - foot).max(0.0);
                p.x += up * 0.45;
                p.y = p.y.max(foot - 0.1);
                p
            })
            .collect();
        for (k, f) in shape.faces.iter().enumerate() {
            let (a, b, c) = (points[f[0]], points[f[1]], points[f[2]]);
            let n = (b - a).cross(c - a).normalize_or_zero();
            let vary = 0.82 + 0.3 * r(l + k as i32, 225);
            // Silvery undersides turned up by the wind on the crown.
            let colour = blend(leaf.map(|v| v * vary), hex(0x9aa37a), (n.y.max(0.0) * 0.35) * r(l + k as i32, 226));
            batch.tri(a, b, c, colour, 0.25);
        }
    }
}

fn tuft(batch: &mut Batch, world: &World, id: i32, t: &Tuft, shape: &Ball) {
    let r = |k: i32, salt: u32| world.scatter(k, id, salt);
    let s = t.size;
    match t.kind {
        Growth::Tussock => {
            // A fountain of dry blades round a dark heart, last year's straw
            // among this year's green, laid over by the wind. It takes its
            // colour from the turf it stands in.
            let turf = world.colour(t.pos.x, t.pos.z, &world.land(t.pos.x, t.pos.z));
            let straw = blend(turf, hex(0xb7a45c), 0.3 + 0.4 * r(0, 230));
            for k in 0..44 {
                let a = (k as f32 + r(k, 231)) / 44.0 * std::f32::consts::TAU * 5.0;
                let out = Vec3::new(a.cos(), 0.0, a.sin());
                let side = Vec3::new(-a.sin(), 0.0, a.cos()) * 0.0085 * s;
                let reach = (0.05 + 0.34 * r(k, 232)) * s;
                let high = (0.26 + 0.3 * r(k, 229)) * s;
                // Up, then over: each blade bends where the wind catches it.
                let bend = |u: f32| t.pos + out * (0.05 * s + reach * u * u) + Vec3::Y * (high * (u * 1.5 - u * u * 0.62) - 0.03) + Vec3::X * 0.1 * s * u * u;
                let (root, low, knee, tip) = (bend(0.0), bend(0.4), bend(0.75), bend(1.1));
                let colour = blend(straw, hex(0xd9c98a), 0.35 * r(k, 233)).map(|v| v * (0.8 + 0.3 * r(k, 234)));
                let foot = blend(turf, colour, 0.35).map(|v| v * 0.62);
                let mid = blend(foot, colour, 0.55);
                batch.tri(root - side, root + side, low + side, foot, 0.8);
                batch.tri(root - side, low + side, low - side, foot, 0.8);
                batch.tri(low - side, low + side, knee + side * 0.8, mid, 0.8);
                batch.tri(low - side, knee + side * 0.8, knee - side * 0.8, mid, 0.8);
                batch.tri(knee - side * 0.8, knee + side * 0.8, tip, colour, 0.8);
            }
        }
        Growth::Heath => {
            // Crowberry and heather: a low dark cushion, some of it in flower.
            // It creeps, so it lies along the slope it grows on.
            let lie = Quat::from_rotation_arc(Vec3::Y, world.normal(t.pos.x, t.pos.z));
            let leaf = blend(hex(0x3a4826), hex(0x565230), r(0, 235));
            let bloom = r(1, 236) < 0.3;
            let rough = |k: i32| t.pos + lie * (shape.points[k as usize] * Vec3::new(0.42, 0.15, 0.42)) * s * (0.85 + 0.3 * r(k, 237));
            for (k, f) in shape.faces.iter().enumerate() {
                let [a, b, c] = f.map(|i| rough(i as i32));
                batch.tri(a, b, c, leaf.map(|v| v * (0.75 + 0.2 * r(k as i32, 238))), 0.55);
            }
            // The cushion bristles all over with sprigs.
            for k in 0..190 {
                let (a, out) = (r(k, 244) * std::f32::consts::TAU, r(k, 245).sqrt());
                let from = Vec3::new(a.cos() * out, (1.0 - out * out).max(0.0).sqrt(), a.sin() * out);
                let foot = t.pos + lie * (from * Vec3::new(0.6, 0.18, 0.6)) * s;
                let tip = foot + lie * (from * 0.7 + Vec3::Y * 0.9).normalize() * (0.06 + 0.08 * r(k, 246)) * s;
                let side = lie * Vec3::new(-a.sin(), 0.0, a.cos()) * (0.018 + 0.014 * r(k, 247)) * s;
                let mut colour = blend(leaf, hex(0x76803c), 0.2 + 0.5 * r(k, 248));
                if bloom && r(k, 239) < 0.6 {
                    colour = blend(colour, hex(0xb5709c), 0.75);
                }
                batch.tri(foot - side, foot + side, tip, colour, 0.75);
            }
        }
        Growth::Lupine => {
            // A few spires of blue over a mound of leaf.
            let leaf = hex(0x55763a);
            for k in 0..5 {
                let a = (k as f32 + r(k, 240)) / 5.0 * std::f32::consts::TAU;
                let out = Vec3::new(a.cos(), 0.0, a.sin());
                let side = Vec3::new(-a.sin(), 0.0, a.cos());
                let root = t.pos + out * 0.2 * s;
                let colour = leaf.map(|v| v * (0.8 + 0.3 * r(k, 241)));
                batch.tri(t.pos - side * 0.2 * s, t.pos + side * 0.2 * s, root + out * 0.22 * s + Vec3::Y * 0.2 * s, colour, 0.7);
                let foot = root + Vec3::Y * 0.16 * s;
                let high = (0.45 + 0.35 * r(k, 242)) * s;
                let tip = foot + Vec3::Y * high + out * 0.04;
                let flower = blend(hex(0x5a55c4), hex(0x8a6fd0), r(k, 243));
                let w = 0.055 * s;
                batch.tri(foot - side * w, foot + side * w, tip, flower, 0.6);
                batch.tri(foot - out * w, foot + out * w, tip, flower.map(|v| v * 0.85), 0.6);
            }
        }
        Growth::Fern => {
            // A shuttlecock of fronds, each arching over to its tip.
            for k in 0..9 {
                let a = (k as f32 + r(k, 250)) / 9.0 * std::f32::consts::TAU;
                let (out, side) = (Vec3::new(a.cos(), 0.0, a.sin()), Vec3::new(-a.sin(), 0.0, a.cos()));
                let long = (0.34 + 0.2 * r(k, 251)) * s;
                let arch = |u: f32| t.pos + out * long * u + Vec3::Y * long * (1.35 * u - 1.15 * u * u);
                let (low, mid, tip) = (arch(0.25), arch(0.6), arch(1.05));
                let leaf = blend(hex(0x40602a), hex(0x7a8f3f), r(k, 252));
                for (sign, light) in [(-1.0, 1.0), (1.0, 0.82)] {
                    // Folded along the rib, so one half is always in shade.
                    let edge = |p: Vec3, wide: f32| p + side * sign * wide * s - Vec3::Y * wide * 0.45 * s;
                    let colour = leaf.map(|v| v * light);
                    batch.tri(t.pos, edge(low, 0.055), low, colour.map(|v| v * 0.7), 0.6);
                    batch.tri(low, edge(low, 0.055), edge(mid, 0.085), colour.map(|v| v * 0.85), 0.6);
                    batch.tri(low, edge(mid, 0.085), mid, colour.map(|v| v * 0.85), 0.6);
                    batch.tri(mid, edge(mid, 0.085), tip, colour, 0.6);
                }
            }
        }
        Growth::Putchki => {
            // Broad crumpled leaves, and over them stout stems that branch
            // into flat plates of small white flowers.
            for k in 0..5 {
                let a = (k as f32 + r(k, 253)) / 5.0 * std::f32::consts::TAU;
                let (out, side) = (Vec3::new(a.cos(), 0.0, a.sin()), Vec3::new(-a.sin(), 0.0, a.cos()));
                let high = (0.2 + 0.18 * r(k, 254)) * s;
                let (near, far) = (t.pos + out * 0.1 * s + Vec3::Y * high, t.pos + out * 0.46 * s + Vec3::Y * high * 0.8);
                let leaf = blend(hex(0x4c6a2c), hex(0x71893c), r(k, 255));
                for (sign, light) in [(-1.0, 1.0), (1.0, 0.85)] {
                    let lobe = t.pos + out * 0.27 * s + side * sign * 0.19 * s + Vec3::Y * high * 0.95;
                    batch.tri(near, lobe, far, leaf.map(|v| v * light), 0.65);
                }
                batch.tri(t.pos - side * 0.012, t.pos + side * 0.012, near, leaf.map(|v| v * 0.7), 0.65);
            }
            for k in 0..3 {
                let a = r(k, 256) * std::f32::consts::TAU;
                let top = t.pos + Vec3::new(a.cos() * 0.16, 0.62 + 0.42 * r(k, 257), a.sin() * 0.16) * s;
                for turn in [0.0, 1.57] {
                    let side = Vec3::new((a + turn).cos(), 0.0, (a + turn).sin()) * 0.013 * s;
                    batch.tri(t.pos - side, t.pos + side, top + side * 0.6, hex(0x74813f), 0.6);
                    batch.tri(t.pos - side, top + side * 0.6, top - side * 0.6, hex(0x74813f), 0.6);
                }
                let wide = (0.09 + 0.06 * r(k, 258)) * s;
                for j in 0..7 {
                    let at = |j: i32| {
                        let b = a + j as f32 / 7.0 * std::f32::consts::TAU;
                        top + Vec3::new(b.cos() * wide, 0.035 * s, b.sin() * wide)
                    };
                    let bloom = blend(hex(0xf1eedd), hex(0xcfd0a8), r(k * 7 + j, 259) * 0.6);
                    batch.tri(top, at(j), at(j + 1), hex(0x8f9a58), 0.5);
                    batch.tri(top + Vec3::Y * 0.055 * s, at(j), at(j + 1), bloom, 0.75);
                }
            }
        }
    }
}

/// The squares the low growth is grown in, m.
pub const PATCH: f32 = 64.0;

/// All the low growth in one square, measured from its corner.
pub fn tufts(world: &World, at: (i32, i32)) -> Option<Mesh> {
    let min = Vec2::new(at.0 as f32, at.1 as f32) * PATCH;
    let from = Vec3::new(min.x, 0.0, min.y);
    let shape = ball(false);
    let mut batch = Batch::default();
    for (n, t) in island::cover_in(world, min, min + Vec2::splat(PATCH)).iter().enumerate() {
        let id = (t.pos.x * 7.0) as i32 ^ ((t.pos.z * 7.0) as i32).wrapping_mul(31) ^ n as i32;
        let limp = match t.kind {
            Growth::Tussock => 0.45,
            Growth::Lupine => 0.35,
            Growth::Heath => 0.12,
            Growth::Fern => 0.38,
            Growth::Putchki => 0.24,
        };
        // Big enough to be missed, so none of it goes until a fair way off.
        batch.root = Some(Root { at: t.pos, own: 0.35 + 0.65 * world.scatter(0, id, 249), limp });
        tuft(&mut batch, world, id, t, &shape);
    }
    batch.positions.iter_mut().for_each(|p| *p = (Vec3::from_array(*p) - from).to_array());
    batch.roots.iter_mut().for_each(|r| *r = (Vec2::from_array(*r) - min).to_array());
    (!batch.positions.is_empty()).then(|| batch.mesh())
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup);
}

fn setup(mut commands: Commands, world: Res<crate::Island>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let world = &world.0;
    let key = |x: f32, z: f32| ((x / CHUNK) as i32, (z / CHUNK) as i32);
    let (plain, fine) = (ball(false), ball(true));
    let mut solid: HashMap<(i32, i32), Batch> = HashMap::new();
    for (id, ob) in world.obstacles.iter().enumerate() {
        let batch = match ob.look {
            Look::Rock | Look::Willow => solid.entry(key(ob.centre.x, ob.centre.z)).or_default(),
            _ => continue,
        };
        if ob.look == Look::Rock {
            rock(batch, world, id as i32, ob, if ob.half.x > 0.5 { &fine } else { &plain });
        } else {
            willow(batch, world, id as i32, ob, &plain);
        }
    }
    let material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.95,
        reflectance: 0.1,
        // Seen from behind, a blade keeps the light it was given.
        cull_mode: None,
        ..default()
    });
    for (_, batch) in solid {
        commands.spawn((Mesh3d(meshes.add(batch.mesh())), MeshMaterial3d(material.clone()), Transform::IDENTITY));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tufts_stand_on_the_ground_in_their_own_square() {
        let world = World::new(42);
        let at = (44, 26);
        let mesh = tufts(&world, at).unwrap();
        let read = |id: bevy::mesh::MeshVertexAttribute| match mesh.attribute(id).cloned() {
            Some(bevy::mesh::VertexAttributeValues::Float32x3(v)) => v.iter().map(|p| Vec3::from_array(*p)).collect::<Vec<_>>(),
            Some(bevy::mesh::VertexAttributeValues::Float32x2(v)) => v.iter().map(|p| Vec3::new(p[0], 0.0, p[1])).collect(),
            _ => panic!(),
        };
        let (points, roots, own) = (read(Mesh::ATTRIBUTE_POSITION), read(Mesh::ATTRIBUTE_UV_1), read(Mesh::ATTRIBUTE_UV_0));
        assert!(points.len() > 3000);
        for ((p, root), own) in points.iter().zip(&roots).zip(&own).step_by(97) {
            assert!((0.0..=PATCH).contains(&root.x) && (0.0..=PATCH).contains(&root.z) && p.distance(Vec3::new(root.x, p.y, root.z)) < 2.0);
            let ground = world.height(at.0 as f32 * PATCH + root.x, at.1 as f32 * PATCH + root.z);
            assert!((p.y - own.x - ground).abs() < 0.05, "rooted in the ground");
        }
    }
}
