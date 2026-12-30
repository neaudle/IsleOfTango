// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A fish on its side: nose to -z, back to +x. Some are cod, some are red
//! rockfish and some greenling. All are drawn as one of 3 kg and stretched to
//! the size of the one that was caught (`things::follow`).

use super::*;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use std::f32::consts::TAU;

pub struct View;

/// Back, side and belly, and its fins.
struct Coat {
    back: u32,
    side: u32,
    belly: u32,
    fin: u32,
    /// How far the spots stand out, and how deep it is for its length.
    spots: f32,
    deep: f32,
    /// How far the tail is cut in.
    fork: f32,
}

const COATS: [Coat; 3] = [
    Coat { back: 0x5f5a3a, side: 0x9a8f62, belly: 0xe9e2cc, fin: 0x6d6644, spots: 0.35, deep: 0.92, fork: 0.12 },
    Coat { back: 0xc2452a, side: 0xe07a45, belly: 0xf4cfae, fin: 0xb23c2a, spots: 0.2, deep: 1.0, fork: 0.05 },
    Coat { back: 0x2f5a5c, side: 0x5f9088, belly: 0xd9dfc8, fin: 0x3f6b66, spots: 0.5, deep: 0.86, fork: 0.02 },
];

#[derive(Default)]
struct Skin {
    at: Vec<[f32; 3]>,
    colour: Vec<[f32; 4]>,
    order: Vec<u32>,
}

fn rgb(hex: u32) -> Vec3 {
    let c = srgb(hex).to_linear();
    Vec3::new(c.red, c.green, c.blue)
}

impl Skin {
    fn point(&mut self, p: Vec3, c: Vec3) -> u32 {
        self.at.push(p.to_array());
        self.colour.push([c.x, c.y, c.z, 1.0]);
        self.at.len() as u32 - 1
    }

    /// A fin: a flat patch between a line on the body and its own edge.
    fn fin(&mut self, root: &[Vec3], edge: &[Vec3], c: Vec3) {
        for k in 1..root.len() {
            let q = [root[k - 1], root[k], edge[k], edge[k - 1]];
            for lift in [0.002, -0.002] {
                let n: Vec<u32> = q.iter().enumerate().map(|(i, p)| self.point(*p + Vec3::Y * lift, if i < 2 { c } else { c * 1.35 })).collect();
                if lift > 0.0 {
                    self.order.extend([n[0], n[1], n[2], n[0], n[2], n[3], n[0], n[2], n[1], n[0], n[3], n[2]]);
                }
            }
        }
    }

    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.at)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colour)
            .with_inserted_indices(Indices::U32(self.order))
            .with_computed_normals()
    }
}

/// How deep the body is this far from nose to tail, as a share of the most:
/// a blunt head, fullest behind the gills, and a narrow wrist to the tail.
fn depth(s: f32) -> f32 {
    let head = (s / 0.3).min(1.0);
    let taper = ((s - 0.3) / 0.7).max(0.0);
    (head * (2.0 - head)).powf(0.7) * (1.0 - 0.8 * taper * taper * (3.0 - 2.0 * taper))
}

/// The body ends here, and the rest is tail, as a share of its length.
const WRIST: f32 = 0.82;

fn body(coat: &Coat, h: Vec3) -> Mesh {
    const LONG: usize = 18;
    const ROUND: usize = 14;
    let (back, side, belly, fin) = (rgb(coat.back), rgb(coat.side), rgb(coat.belly), rgb(coat.fin));
    let mut skin = Skin::default();
    let deep = h.x * 0.74 * coat.deep;
    let along = |s: f32| -h.z + 2.0 * h.z * WRIST * s;
    // The belly hangs lower than the back is high.
    let edge = |s: f32, up: f32| Vec3::new(up * deep * depth(s) * if up > 0.0 { 0.92 } else { 1.0 }, 0.0, along(s));
    for i in 0..=LONG {
        let s = i as f32 / LONG as f32;
        for j in 0..ROUND {
            let a = j as f32 * TAU / ROUND as f32;
            let (up, out) = (a.cos(), a.sin());
            let p = edge(s, up) + Vec3::Y * out * h.y * depth(s).max(0.02) * (1.0 - 0.25 * s);
            // Dark above, pale below, and blotched where the two meet.
            let k = up + coat.spots * ((s * 23.0 + 3.0 * (up * 4.0).sin()).sin() * (up * 9.0 + s * 31.0).sin());
            let c = if k > 0.0 { side.lerp(back, (k * 1.7).min(1.0)) } else { side.lerp(belly, (-k * 2.2).min(1.0)) };
            // The edge of the gill cover, and the lips.
            let c = if i == 5 && up.abs() < 0.8 || i == 0 { c * 0.62 } else { c };
            skin.point(p, c);
        }
    }
    let n = ROUND as u32;
    for i in 0..LONG as u32 {
        for j in 0..n {
            let (a, b) = (i * n + j, i * n + (j + 1) % n);
            skin.order.extend([a, b, a + n, b, b + n, a + n]);
        }
    }
    let line = |a: f32, b: f32, up: f32| -> Vec<Vec3> { (0..=5).map(|k| edge(a + (b - a) * k as f32 / 5.0, up * 0.93)).collect() };
    let mut fins = |a: f32, b: f32, up: f32, high: f32| {
        let root = line(a, b, up);
        let edge: Vec<Vec3> = root.iter().enumerate().map(|(k, p)| {
            let k = k as f32 / 5.0;
            // Up quickly in front, laid back, and down slowly behind.
            *p + Vec3::new(up * high * deep * (1.0 - (1.0 - k * 3.0).max(0.0).powi(2)) * (1.0 - 0.75 * k), 0.0, h.z * 0.07)
        }).collect();
        skin.fin(&root, &edge, fin);
    };
    fins(0.3, 0.52, 1.0, 0.62);
    fins(0.55, 0.74, 1.0, 0.45);
    fins(0.77, 0.93, 1.0, 0.34);
    fins(0.55, 0.73, -1.0, 0.4);
    fins(0.76, 0.92, -1.0, 0.3);
    fins(0.24, 0.33, -1.0, 0.42);
    // The tail, spread.
    let fan = |k: f32, r: f32| {
        let up = k * 2.0 - 1.0;
        Vec3::new(up * h.x * (0.16 + 0.78 * r), 0.0, along(1.0) + r * 2.0 * h.z * (1.0 - WRIST) * (1.0 - coat.fork * (1.0 - up * up) * 2.2) - 0.004)
    };
    let steps = |r: f32| -> Vec<Vec3> { (0..=6).map(|k| fan(k as f32 / 6.0, r)).collect() };
    skin.fin(&steps(0.0), &steps(0.5), fin);
    skin.fin(&steps(0.5), &steps(1.0), fin * 1.15);
    // One fin behind the gills on either side, lying back along it.
    for y in [1.0, -1.0] {
        let at = |s: f32, up: f32, off: f32| edge(s, up) + Vec3::Y * y * (h.y * depth(s) * 0.93 + off);
        skin.fin(&[at(0.29, 0.02, 0.0), at(0.29, -0.28, 0.0)], &[at(0.47, -0.02, 0.006), at(0.45, -0.4, 0.006)], fin);
    }
    skin.mesh()
}

impl Drawn for View {
    fn build(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, root: Entity, thing: &Thing) {
        let h = ItemKind::Fish.build().0;
        let h = Vec3::new(h.x, h.y, h.z);
        let coat = &COATS[thing.tag.bytes().last().unwrap_or(0) as usize % COATS.len()];
        let wet = materials.add(StandardMaterial { perceptual_roughness: 0.32, reflectance: 0.55, double_sided: true, cull_mode: None, ..default() });
        part(commands, meshes, root, body(coat, h), wet, Transform::IDENTITY);
        let (white, black) = (paint(materials, 0xe8d9a0, 0.3), paint(materials, 0x15171a, 0.15));
        let at = Vec3::new(h.x * 0.2, 0.0, h.z * (-1.0 + 2.0 * WRIST * 0.125));
        for y in [1.0, -1.0] {
            let out = Vec3::Y * y * h.y * depth(0.125) * 0.9;
            part(commands, meshes, root, Mesh::from(Sphere::new(0.0125)), white.clone(), Transform::from_translation(at + out).with_scale(Vec3::new(1.0, 0.5, 1.0)));
            part(commands, meshes, root, Mesh::from(Sphere::new(0.0085)), black.clone(), Transform::from_translation(at + out + Vec3::Y * y * 0.0035).with_scale(Vec3::new(1.0, 0.5, 1.0)));
        }
    }
}
