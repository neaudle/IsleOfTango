// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Shapes that grow into each other. A head is a handful of soft lumps
//! described by how far any point is from their joined surface; `carve`
//! turns that into a mesh. Ears, horns and locks of hair are drawn out
//! along a curve instead.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use tango_core::noise::rand01;

pub type Rgb = Vec3;

pub fn hex(c: u32) -> Rgb {
    let c = Color::srgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8).to_linear();
    Vec3::new(c.red, c.green, c.blue)
}

pub fn ease(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The nearer of two surfaces, melted together over `k`.
pub fn join(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

/// The first with the second scooped out of it.
pub fn scoop(a: f32, b: f32, k: f32) -> f32 {
    -join(-a, b, k)
}

pub fn ball(p: Vec3, at: Vec3, r: Vec3) -> f32 {
    let q = p - at;
    let k0 = (q / r).length();
    let k1 = (q / (r * r)).length();
    if k1 < 1e-6 { -r.min_element() } else { k0 * (k0 - 1.0) / k1 }
}

/// A rounded cone from `a` to `b`, `flat` times as tall as it is wide.
pub fn taper(p: Vec3, a: Vec3, b: Vec3, ra: f32, rb: f32, flat: f32) -> f32 {
    let squash = Vec3::new(1.0, 1.0 / flat, 1.0);
    let (p, a, b) = (p * squash, a * squash, b * squash);
    let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
    (p.distance(a.lerp(b, t)) - (ra + (rb - ra) * t)) * flat.min(1.0)
}

/// How far from the middle of its own lock of wool a point is, 0 at the
/// middle to about 1 in the parting, for locks as big as `size`; and a number
/// from 0 to 1 that belongs to that lock alone.
pub fn tuft(p: Vec3, size: Vec3) -> (f32, f32) {
    let q = p / size;
    let low = (q - 0.5).floor();
    let (mut near, mut own) = (f32::MAX, 0.0);
    for k in 0..8 {
        let cell = low + Vec3::new((k & 1) as f32, (k >> 1 & 1) as f32, (k >> 2 & 1) as f32);
        let (x, y) = (cell.x as i32 + 57 * cell.z as i32, cell.y as i32);
        let own_ = Vec3::new(rand01(x, y, 71), rand01(x, y, 72), rand01(x, y, 73));
        let d = q.distance(cell + 0.25 + own_ * 0.5);
        if d < near {
            (near, own) = (d, own_.x);
        }
    }
    (near / 0.8, own)
}

#[derive(Default)]
pub struct Skin {
    pub points: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub colours: Vec<Rgb>,
    pub faces: Vec<u32>,
}

impl Skin {
    pub fn add(&mut self, other: Skin) {
        let n = self.points.len() as u32;
        self.points.extend(other.points);
        self.normals.extend(other.normals);
        self.colours.extend(other.colours);
        self.faces.extend(other.faces.iter().map(|i| i + n));
    }

    pub fn copy(&self) -> Skin {
        Skin { points: self.points.clone(), normals: self.normals.clone(), colours: self.colours.clone(), faces: self.faces.clone() }
    }

    /// Without the faces that lie wholly where `hidden` says nobody will see them.
    pub fn without(self, hidden: impl Fn(Vec3) -> bool) -> Skin {
        let gone: Vec<bool> = self.points.iter().map(|p| hidden(*p)).collect();
        let mut left = Skin::default();
        let mut place = vec![u32::MAX; self.points.len()];
        for f in self.faces.chunks_exact(3).filter(|f| !f.iter().all(|i| gone[*i as usize])) {
            for i in f.iter().map(|i| *i as usize) {
                if place[i] == u32::MAX {
                    place[i] = left.points.len() as u32;
                    left.points.push(self.points[i]);
                    left.normals.push(self.normals[i]);
                    left.colours.push(self.colours[i]);
                }
                left.faces.push(place[i]);
            }
        }
        left
    }

    /// The same on the other side of the face.
    pub fn mirrored(mut self) -> Skin {
        for v in self.points.iter_mut().chain(&mut self.normals) {
            v.x = -v.x;
        }
        for f in self.faces.chunks_exact_mut(3) {
            f.swap(1, 2);
        }
        self
    }

    pub fn mesh(self, scale: f32) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points.iter().map(|p| (*p * scale).to_array()).collect::<Vec<_>>())
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals.iter().map(|n| n.to_array()).collect::<Vec<_>>())
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colours.iter().map(|c| [c.x, c.y, c.z, 1.0]).collect::<Vec<_>>())
            .with_inserted_indices(Indices::U32(self.faces))
    }

    /// Give every point the average of the faces round it, for shapes drawn by hand.
    pub fn smooth(&mut self) {
        self.normals = vec![Vec3::ZERO; self.points.len()];
        for f in self.faces.chunks_exact(3) {
            let [a, b, c] = [f[0] as usize, f[1] as usize, f[2] as usize];
            let n = (self.points[b] - self.points[a]).cross(self.points[c] - self.points[a]);
            for i in [a, b, c] {
                self.normals[i] += n;
            }
        }
        for n in &mut self.normals {
            *n = n.normalize_or(Vec3::Y);
        }
    }

    /// Turn a closed shape the right way out if it was drawn inside out.
    pub fn facing_out(&mut self) {
        facing_out(self);
    }
}

pub fn slope(shape: &impl Fn(Vec3) -> f32, p: Vec3) -> Vec3 {
    let e = 0.01;
    let along = |v: Vec3| shape(p + v * e) - shape(p - v * e);
    Vec3::new(along(Vec3::X), along(Vec3::Y), along(Vec3::Z)).normalize_or(Vec3::Y)
}

/// The surface where `shape` is nought, inside the box from `lo` to `hi`,
/// in cells `cell` across, coloured by place and by which way it faces.
pub fn carve(shape: impl Fn(Vec3) -> f32, colour: impl Fn(Vec3, Vec3) -> Rgb, lo: Vec3, hi: Vec3, cell: f32) -> Skin {
    let n = ((hi - lo) / cell).ceil().as_uvec3() + UVec3::ONE;
    let at = |x: u32, y: u32, z: u32| lo + Vec3::new(x as f32, y as f32, z as f32) * cell;
    let id = |x: u32, y: u32, z: u32| (x + n.x * (y + n.y * z)) as usize;
    let mut field = vec![f32::MAX; (n.x * n.y * n.z) as usize];
    for z in 0..n.z {
        for y in 0..n.y {
            let mut x = 0;
            while x < n.x {
                let d = shape(at(x, y, z));
                field[id(x, y, z)] = d;
                // Well clear of the surface there is nothing to find for a while.
                let skip = ((d.abs() * 0.6 / cell) as u32).saturating_sub(2).min(n.x - 1 - x);
                for k in 1..=skip {
                    field[id(x + k, y, z)] = d;
                }
                x += skip + 1;
            }
        }
    }
    let mut skin = Skin::default();
    let mut place = vec![u32::MAX; field.len()];
    const EDGES: [(usize, usize); 12] = [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)];
    for z in 0..n.z - 1 {
        for y in 0..n.y - 1 {
            for x in 0..n.x - 1 {
                let corner = |k: usize| (x + (k as u32 & 1), y + (k as u32 >> 1 & 1), z + (k as u32 >> 2 & 1));
                let d: [f32; 8] = std::array::from_fn(|k| {
                    let (a, b, c) = corner(k);
                    field[id(a, b, c)]
                });
                let inside = d.iter().filter(|v| **v < 0.0).count();
                if inside == 0 || inside == 8 {
                    continue;
                }
                let (mut sum, mut count) = (Vec3::ZERO, 0.0);
                for (a, b) in EDGES {
                    if (d[a] < 0.0) != (d[b] < 0.0) {
                        let (pa, pb) = (corner(a), corner(b));
                        sum += at(pa.0, pa.1, pa.2).lerp(at(pb.0, pb.1, pb.2), d[a] / (d[a] - d[b]));
                        count += 1.0;
                    }
                }
                let mut p = sum / count;
                // Pull it onto the true surface, never out of its own cell.
                let near = p;
                for _ in 0..2 {
                    p -= slope(&shape, p) * shape(p).clamp(-cell, cell) * 0.7;
                }
                p = p.clamp(near - cell * 0.5, near + cell * 0.5);
                let normal = slope(&shape, p);
                place[id(x, y, z)] = skin.points.len() as u32;
                skin.points.push(p);
                skin.normals.push(normal);
                skin.colours.push(colour(p, normal));
            }
        }
    }
    let mut quad = |a: u32, b: u32, c: u32, d: u32, flip: bool| {
        if [a, b, c, d].contains(&u32::MAX) {
            return;
        }
        skin.faces.extend(if flip { [a, c, b, a, d, c] } else { [a, b, c, a, c, d] });
    };
    for z in 1..n.z - 1 {
        for y in 1..n.y - 1 {
            for x in 1..n.x - 1 {
                let here = field[id(x, y, z)] < 0.0;
                if here != (field[id(x + 1, y, z)] < 0.0) {
                    quad(place[id(x, y - 1, z - 1)], place[id(x, y, z - 1)], place[id(x, y, z)], place[id(x, y - 1, z)], !here);
                }
                if here != (field[id(x, y + 1, z)] < 0.0) {
                    quad(place[id(x - 1, y, z - 1)], place[id(x - 1, y, z)], place[id(x, y, z)], place[id(x, y, z - 1)], !here);
                }
                if here != (field[id(x, y, z + 1)] < 0.0) {
                    quad(place[id(x - 1, y - 1, z)], place[id(x, y - 1, z)], place[id(x, y, z)], place[id(x - 1, y, z)], !here);
                }
            }
        }
    }
    skin
}

/// Where a straight line first meets the shape.
/// Where it only passes the shape by, the place it came nearest.
pub fn meet(shape: &impl Fn(Vec3) -> f32, from: Vec3, along: Vec3) -> Vec3 {
    let mut p = from;
    let mut nearest = (f32::MAX, from);
    for _ in 0..48 {
        let d = shape(p);
        if d.abs() < nearest.0 {
            nearest = (d.abs(), p);
        }
        // Nothing is as far across as this, so it has gone by.
        if d.abs() < 5e-4 || p.distance(from) > 4.0 {
            break;
        }
        p += along * d * 0.8;
    }
    nearest.1
}

/// How many times a lock is cut across below its root, and how many points
/// go round each cut. They are counted from the root down.
pub const LOCK: (usize, usize) = (9, 8);

/// A lock of hair, a horn or a tuft: drawn out from `root` past `bend` to a
/// point at `tip`, `wide` across and `flat` times as thick.
pub fn lock(root: Vec3, bend: Vec3, tip: Vec3, wide: f32, flat: f32, face: Vec3, from: Rgb, to: Rgb) -> Skin {
    const RINGS: usize = LOCK.0;
    const ROUND: usize = LOCK.1;
    let mut skin = Skin::default();
    for i in 0..=RINGS {
        let t = i as f32 / RINGS as f32;
        let p = root * (1.0 - t) * (1.0 - t) + bend * 2.0 * t * (1.0 - t) + tip * t * t;
        let along = ((bend - root) * (1.0 - t) + (tip - bend) * t).normalize_or(Vec3::Y);
        let across = along.cross(face).normalize_or(Vec3::X);
        let out = across.cross(along).normalize_or(face);
        // Full a third of the way down, then away to nothing.
        let w = wide * (0.62 + 0.38 * ease(0.0, 0.35, t)) * (1.0 - t.powf(2.4)).max(0.004);
        for k in 0..ROUND {
            let a = k as f32 / ROUND as f32 * std::f32::consts::TAU;
            skin.points.push(p + across * a.cos() * w + out * a.sin() * w * flat);
            skin.colours.push(from.lerp(to, ease(0.15, 1.0, t)));
        }
    }
    for i in 0..RINGS as u32 {
        for k in 0..ROUND as u32 {
            let r = ROUND as u32;
            let (a, b, c, d) = (i * r + k, i * r + (k + 1) % r, (i + 1) * r + (k + 1) % r, (i + 1) * r + k);
            skin.faces.extend([a, b, c, a, c, d]);
        }
    }
    skin.smooth();
    facing_out(&mut skin);
    skin
}

/// An ear standing up its own y axis with its cup towards -z.
pub struct Leaf {
    pub long: f32,
    pub wide: f32,
    pub cup: f32,
    /// A round ear rather than a pointed one.
    pub round: bool,
    /// How far the tip leans back.
    pub back: f32,
}

pub fn leaf(shape: &Leaf, fur: Rgb, inner: Rgb, tip: Rgb) -> Skin {
    const RINGS: usize = 14;
    const HALF: usize = 9;
    let mut skin = Skin::default();
    for i in 0..=RINGS {
        let t = i as f32 / RINGS as f32;
        let w = shape.wide
            * if shape.round {
                (1.0 - (t * 1.25 - 0.25).max(0.0).powi(2)).max(0.0).sqrt().max(0.02)
            } else {
                (0.72 + 1.15 * t - 1.87 * t * t).max(0.0).powf(0.85).max(0.004)
            };
        let spine = Vec3::new(0.0, shape.long * t, shape.back * t * t);
        let thick = shape.wide * 0.13 * (1.0 - 0.6 * t);
        // Round the back from one edge to the other, then across the cup.
        for k in 0..2 * HALF {
            let outer = k < HALF;
            let a = if outer { k as f32 / (HALF - 1) as f32 * 2.0 - 1.0 } else { 1.0 - (k - HALF) as f32 / (HALF - 1) as f32 * 2.0 };
            let fold = -shape.cup * w * a * a;
            let lift = if outer { thick * (1.0 - a.powi(4)) } else { -0.12 * thick * (1.0 - a.powi(4)) };
            skin.points.push(spine + Vec3::new(a * w, 0.0, fold + lift));
            let rim = (1.0 - ease(0.62, 0.8, a.abs())) * (1.0 - ease(0.8, 0.93, t));
            let coat = fur.lerp(tip, ease(0.62, 0.86, t));
            skin.colours.push(if outer { coat } else { coat.lerp(inner, rim) });
        }
    }
    let r = 2 * HALF as u32;
    for i in 0..RINGS as u32 {
        for k in 0..r {
            let (a, b, c, d) = (i * r + k, i * r + (k + 1) % r, (i + 1) * r + (k + 1) % r, (i + 1) * r + k);
            skin.faces.extend([a, c, b, a, d, c]);
        }
    }
    skin.smooth();
    facing_out(&mut skin);
    skin
}

/// A fin: a thin web from the line `root` draws to the line `edge` draws, both
/// from 0 to 1 across it, held out by `rays` bones and scalloped between them.
pub fn fin(root: impl Fn(f32) -> Vec3, edge: impl Fn(f32) -> Vec3, flat: Vec3, thick: f32, rays: usize, from: Rgb, to: Rgb) -> Skin {
    const OUT: usize = 9;
    let across = rays * 4;
    let mut skin = Skin::default();
    for side in [1.0f32, -1.0] {
        let first = skin.points.len() as u32;
        for i in 0..=across {
            let u = i as f32 / across as f32;
            // 1 along a bone, 0 halfway between two.
            let bone = (u * rays as f32 * std::f32::consts::PI).cos().powi(2);
            for j in 0..=OUT {
                let t = j as f32 / OUT as f32;
                let web = root(u).lerp(edge(u), t * (1.0 - 0.1 * (1.0 - bone) * t));
                // Both sides meet all the way round.
                let deep = thick * (1.0 - t * t) * ease(0.0, 0.12, t) * (1.0 - (2.0 * u - 1.0).abs().powi(8)) * (0.45 + 0.55 * bone);
                skin.points.push(web + flat * side * deep);
                let tint = from.lerp(to, ease(0.2, 0.85, t));
                skin.colours.push(tint * (1.0 - 0.32 * ease(0.55, 1.0, bone) * (1.0 - 0.5 * t)));
            }
        }
        let row = OUT as u32 + 1;
        for i in 0..across as u32 {
            for j in 0..OUT as u32 {
                let a = first + i * row + j;
                let [b, c, d] = [a + 1, a + row + 1, a + row];
                skin.faces.extend(if side > 0.0 { [a, b, c, a, c, d] } else { [a, c, b, a, d, c] });
            }
        }
    }
    skin.smooth();
    facing_out(&mut skin);
    skin
}

/// Turn a closed shape the right way out if it was drawn inside out.
fn facing_out(skin: &mut Skin) {
    let volume: f32 = skin.faces.chunks_exact(3).map(|f| skin.points[f[0] as usize].dot(skin.points[f[1] as usize].cross(skin.points[f[2] as usize]))).sum();
    if volume < 0.0 {
        for f in skin.faces.chunks_exact_mut(3) {
            f.swap(1, 2);
        }
        for n in &mut skin.normals {
            *n = -*n;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_carved_ball_is_whole_and_faces_outwards() {
        let r = Vec3::new(1.0, 0.8, 1.1);
        let skin = carve(|p| ball(p, Vec3::ZERO, r), |_, _| Vec3::ONE, Vec3::splat(-1.4), Vec3::splat(1.4), 0.1);
        for f in skin.faces.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|k| skin.points[f[k] as usize]);
            assert!((b - a).cross(c - a).dot(a + b + c) >= -1e-6, "a face looks inwards");
        }
        // Every edge is shared by exactly two faces, once each way.
        let mut edges = std::collections::HashMap::new();
        for f in skin.faces.chunks_exact(3) {
            for (a, b) in [(f[0], f[1]), (f[1], f[2]), (f[2], f[0])] {
                *edges.entry((a.min(b), a.max(b))).or_insert(0) += if a < b { 1 } else { -1 };
            }
        }
        assert!(edges.values().all(|n| *n == 0), "there is a hole in it");
        assert!(skin.points.iter().all(|p| ball(*p, Vec3::ZERO, r).abs() < 0.02));
    }
}
