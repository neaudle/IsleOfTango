// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Rock, and the `Batch` that everything wild is built up in. Rocks are drawn
//! from the same obstacle list the rover collides with, so the boulder on
//! screen is the boulder under the wheel. They are gathered into one mesh per
//! 256 m square, so a whole hillside costs a handful of draws. Trees and
//! thickets are in `groves.rs`, low growth in `tufts.rs`.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::collections::HashMap;
use tango_core::world::{Look, Obstacle, World};

pub const CHUNK: f32 = 256.0;

#[derive(Default)]
pub struct Batch {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colours: Vec<[f32; 4]>,
    /// The plant being drawn, and for every corner what `turf.wgsl` wants to
    /// know of it: height above the root and the plant's own number, then
    /// where the root is. What stands stock still has none.
    pub root: Option<Root>,
    own: Vec<[f32; 2]>,
    roots: Vec<[f32; 2]>,
}

#[derive(Clone, Copy)]
pub struct Root {
    pub at: Vec3,
    pub own: f32,
    /// How readily it gives, where a blade of grass is 1.
    pub limp: f32,
}

/// Added to `limp` for leaf up on a bough, out of reach of wheels.
pub const ALOFT: f32 = 1.0;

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
    /// One corner, with a colour and a light of its own. Three make a face.
    pub fn put(&mut self, at: Vec3, normal: Vec3, colour: [f32; 3]) {
        self.positions.push(at.to_array());
        self.normals.push(normal.normalize_or(Vec3::Y).to_array());
        let mut colour = lin(colour);
        if let Some(root) = self.root {
            self.own.push([at.y - root.at.y, root.own]);
            self.roots.push([root.at.x, root.at.z]);
            colour[3] = root.limp;
        }
        self.colours.push(colour);
    }

    /// A leaf folded along its rib, `wide` from rib to edge. It takes the
    /// light of `normal`, one half a little in the other's shade.
    pub fn leaf(&mut self, base: Vec3, tip: Vec3, wide: Vec3, normal: Vec3, low: [f32; 3], high: [f32; 3]) {
        let mid = base.lerp(tip, 0.45);
        let across = wide.normalize_or_zero() * 0.45;
        for (sign, light) in [(-1.0, 0.86), (1.0, 1.04)] {
            let n = normal + across * sign;
            self.put(base, n, low.map(|v| v * light));
            self.put(mid + wide * sign, n, blend(low, high, 0.6).map(|v| v * light));
            self.put(tip, n, high.map(|v| v * light));
        }
    }

    /// A stalk seen from every side, half as wide at the top.
    pub fn stalk(&mut self, foot: Vec3, top: Vec3, wide: f32, low: [f32; 3], high: [f32; 3]) {
        for side in [Vec3::X * wide * 0.5, Vec3::Z * wide * 0.5] {
            let (a, b, c, d) = ((foot - side, low), (foot + side, low), (top + side * 0.5, high), (top - side * 0.5, high));
            for (at, colour) in [a, b, c, a, c, d] {
                self.put(at, Vec3::Y, colour);
            }
        }
    }

    /// What grew in one square, measured from its corner.
    pub fn settle(mut self, min: Vec2) -> Option<Mesh> {
        for p in &mut self.positions {
            *p = [p[0] - min.x, p[1], p[2] - min.y];
        }
        for r in &mut self.roots {
            *r = [r[0] - min.x, r[1] - min.y];
        }
        (!self.positions.is_empty()).then(|| self.mesh())
    }

    pub fn mesh(self) -> Mesh {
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
        for p in [a, b, c] {
            batch.put(p, n, colour);
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup);
}

fn setup(mut commands: Commands, world: Res<crate::Island>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let world = &world.0;
    let key = |x: f32, z: f32| ((x / CHUNK) as i32, (z / CHUNK) as i32);
    let (plain, fine) = (ball(false), ball(true));
    let mut solid: HashMap<(i32, i32), Batch> = HashMap::new();
    for (id, ob) in world.obstacles.iter().enumerate().filter(|(_, ob)| ob.look == Look::Rock) {
        let batch = solid.entry(key(ob.centre.x, ob.centre.z)).or_default();
        rock(batch, world, id as i32, ob, if ob.half.x > 0.5 { &fine } else { &plain });
    }
    let material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.95,
        reflectance: 0.1,
        cull_mode: None,
        ..default()
    });
    for (_, batch) in solid {
        commands.spawn((Mesh3d(meshes.add(batch.mesh())), MeshMaterial3d(material.clone()), Transform::IDENTITY));
    }
}
