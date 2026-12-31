// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The low growth: tussock, heath, lupine, fern and putchki, where
//! `island::cover_in` puts them. `turf` grows them round the camera and keeps
//! them moving.
//!
//! Each is drawn twice. What can be made out from across a valley, its mass
//! and its colour, is one mesh. The petals, leaflets and seed that only show
//! close by are another, laid over the first (`near`), so coming up to a
//! plant adds to it and never swaps it.

use crate::wild::{Batch, Root, blend, hex};
use bevy::prelude::*;
use std::f32::consts::TAU;
use tango_core::island;
use tango_core::world::{Growth, Tuft, World};

/// The squares they are grown in, m, and those of the close detail.
pub const PATCH: f32 = 64.0;
pub const NEAR: f32 = 16.0;

/// (Nothing to set up: `turf` has the squares.)
pub fn plugin(_: &mut App) {}

type Colour = [f32; 3];

/// One plant's own dice, and where it stands.
struct Plant<'a> {
    world: &'a World,
    id: i32,
    at: Vec3,
    s: f32,
    /// The ground's colour there.
    turf: Colour,
}

impl Plant<'_> {
    fn r(&self, k: i32, salt: u32) -> f32 {
        self.world.scatter(k, self.id, salt)
    }
}

/// Out from the middle, and across that.
fn ways(a: f32) -> (Vec3, Vec3) {
    (Vec3::new(a.cos(), 0.0, a.sin()), Vec3::new(-a.sin(), 0.0, a.cos()))
}

fn dim(c: Colour, by: f32) -> Colour {
    c.map(|v| v * by)
}

/// A fountain of blades, last year's straw among this year's green, laid over
/// by the wind, with seed heads nodding above it.
fn tussock(batch: &mut Batch, p: &Plant, near: bool) {
    let s = p.s;
    let green = blend(p.turf, hex(0x7d8c40), 0.45);
    let straw = blend(p.turf, hex(0xc4ad62), 0.45 + 0.3 * p.r(0, 230));
    let (count, wide, salt) = if near { (110, 0.007, 400) } else { (54, 0.012, 230) };
    for k in 0..count {
        let r = |n: u32| p.r(k, salt + n);
        let (out, across) = ways(r(1) * TAU);
        let side = across * wide * s;
        let old = r(2);
        // The old blades lie out round the skirt and the new stand up inside.
        let reach = (0.06 + 0.40 * old * r(3).sqrt()) * s;
        let high = (0.5 - 0.24 * old + 0.16 * r(4)) * s;
        let bend = |u: f32| p.at + out * (0.07 * s * r(5) + reach * u * u) + Vec3::Y * (high * (u * 1.55 - u * u * 0.7) - 0.03) + Vec3::X * 0.14 * s * u * u;
        let (root, low, knee, tip) = (bend(0.0), bend(0.4), bend(0.78), bend(1.15));
        let colour = dim(blend(green, straw, (old * 1.3 - 0.15).clamp(0.0, 1.0)), 0.86 + 0.28 * r(6));
        let foot = dim(blend(p.turf, colour, 0.4), 0.55);
        let mid = blend(foot, colour, 0.65);
        let end = blend(colour, hex(0xe2d49a), 0.45 * old);
        let light = Vec3::Y + out * 0.45;
        for (from, to, a, b, w) in [(root, low, foot, mid, 1.0), (low, knee, mid, colour, 0.7)] {
            for (at, c) in [(from - side, a), (from + side, a), (to + side * w, b), (from - side, a), (to + side * w, b), (to - side * w, b)] {
                batch.put(at, light, c);
            }
        }
        for (at, c) in [(knee - side * 0.7, colour), (knee + side * 0.7, colour), (tip, end)] {
            batch.put(at, light, c);
        }
    }
    // Seed heads: a thin stem that goes over at the top, downwind.
    let seed = blend(hex(0xb99a63), hex(0x8f6f58), p.r(1, 260));
    let pale = blend(seed, hex(0xe8dab0), 0.55);
    for k in 0..3 + (p.r(2, 260) * 5.0) as i32 {
        let r = |n: u32| p.r(k, 261 + n);
        let (out, _) = ways(r(0) * TAU);
        let high = (0.72 + 0.34 * r(1)) * s;
        let bend = |u: f32| p.at + out * (0.05 + 0.16 * u) * s + Vec3::Y * high * (u - 0.22 * u * u * u) + Vec3::X * (0.10 + 0.22 * u) * u * u * s;
        if !near {
            for j in 0..3 {
                let u = j as f32 / 3.0;
                batch.stalk(bend(u), bend(u + 1.0 / 3.0), 0.007 * s, dim(straw, 0.65 + 0.15 * j as f32), dim(straw, 0.8 + 0.1 * j as f32));
            }
            for side in [Vec3::Z * 0.008, Vec3::Y * 0.007] {
                batch.leaf(bend(0.86), bend(1.2), side * s, Vec3::Y, seed, pale);
            }
            continue;
        }
        // Branchlets of it, all combed the one way.
        for j in 0..14 {
            let u = 0.78 + 0.4 * j as f32 / 14.0;
            let from = bend(u);
            let along = (bend(u + 0.08) - from).normalize_or(Vec3::X);
            let sign = if j % 2 == 0 { 1.0 } else { -1.0 };
            let long = (0.12 - 0.05 * j as f32 / 14.0) * s;
            let to = from + (along * 0.8 + Vec3::Z * sign * (0.25 + 0.3 * p.r(k * 14 + j, 266)) - Vec3::Y * 0.35) * long;
            batch.leaf(from, to, along.cross(Vec3::Y).normalize_or(Vec3::Z) * 0.009 * s, Vec3::Y, seed, pale);
        }
    }
}

/// Crowberry and heather: a low mat that creeps along the slope, some of it
/// in flower. Its edge is the ground's own colour, so it has none.
fn heath(batch: &mut Batch, p: &Plant, near: bool) {
    let lie = Quat::from_rotation_arc(Vec3::Y, p.world.normal(p.at.x, p.at.z));
    let leaf = blend(blend(hex(0x44552a), hex(0x625633), p.r(0, 235)), p.turf, 0.25);
    let bloom = p.r(1, 236) < 0.4;
    let pink = blend(hex(0xb5638f), hex(0xcf93b0), p.r(2, 236));
    let round = p.r(3, 236) * TAU;
    // How far out the mat goes that way, and how high it is part of the way.
    let edge = |a: f32| (0.58 + 0.16 * (a * 2.0 + round).sin() + 0.10 * (a * 5.0 + round * 3.0).sin()) * p.s;
    let over = |a: f32, u: f32| {
        let lump = 0.75 + 0.25 * (a * 3.0 + u * 7.0 + round).sin();
        let at = p.at + ways(a).0 * edge(a) * u;
        // It hugs whatever ground is there.
        Vec3::new(at.x, p.world.height(at.x, at.z) + 0.13 * p.s * (1.0 - u * u) * lump - 0.02 * u * u, at.z)
    };
    let light = |a: f32, u: f32| lie * (Vec3::Y + ways(a).0 * u * 0.55);
    // All sprigs with the flower at the tip, and more of them and finer
    // close to.
    let (count, wide, salt) = if near { (520, 0.013, 410) } else { (190, 0.028, 450) };
    for k in 0..count {
        let r = |n: u32| p.r(k, salt + n);
        let (a, u) = (r(0) * TAU, r(1).sqrt() * 1.12);
        let foot = over(a, u);
        let up = light(a, u).normalize();
        let (lean, across) = ways(r(2) * TAU);
        let tall = (0.055 + 0.065 * r(3)) * p.s * (1.2 - 0.5 * u);
        let tip = foot + (up * 0.8 + lean * (0.3 + 0.8 * r(7))) * tall;
        let green = blend(leaf, hex(0x93a04c), 0.25 + 0.65 * r(4));
        let high = if bloom && r(5) < 0.55 { blend(pink, hex(0xe9c2d2), 0.5 * r(6)) } else { green };
        batch.leaf(foot, tip, across * wide * p.s, up, blend(dim(leaf, 0.72), dim(p.turf, 0.8), 0.5 * u * u), high);
    }
}

/// Spires of blue over a mound of fingered leaf.
fn lupine(batch: &mut Batch, p: &Plant, near: bool) {
    let leaf = blend(hex(0x55773a), hex(0x6f8a4a), p.r(0, 240));
    let blue = blend(hex(0x4348b0), hex(0x7a57bd), p.r(1, 240).powi(2));
    let s = p.s;
    let spires = 3 + (p.r(2, 240) * 4.0) as i32;
    for k in 0..spires {
        let r = |n: u32| p.r(k, 241 + n);
        let (out, _) = ways((k as f32 + 0.8 * r(0)) / spires as f32 * TAU);
        let foot = p.at + out * (0.04 + 0.10 * r(1)) * s;
        let high = (0.42 + 0.36 * r(2)) * s;
        let lean = (out * (0.10 + 0.12 * r(3)) + Vec3::X * 0.07) * s;
        let up = |u: f32| foot + Vec3::Y * high * u + lean * u * u;
        // The flower starts part way up, and has opened from the bottom.
        let starts = 0.42 + 0.1 * r(4);
        let on = |u: f32| up(starts + (1.0 - starts) * u);
        let hue = |u: f32| {
            let open = blend(blend(blue, hex(0xb9a8e6), 0.45), blue, (u * 2.4).min(1.0));
            blend(open, hex(0xc3cf9c), ((u - 0.72) / 0.28).max(0.0) * 0.9)
        };
        let girth = |u: f32| 0.052 * s * (1.0 - u).powf(0.55) * (0.82 + 0.18 * (u * 8.0).min(1.0));
        if !near {
            batch.stalk(p.at, up(starts), 0.014 * s, dim(leaf, 0.6), dim(leaf, 0.85));
            // The core sits inside the petals, and in their shade.
            for w in [0.0, 0.25, 0.6, 1.0].windows(2) {
                for j in 0..5 {
                    for (j, u) in [(j, w[0]), (j, w[1]), (j + 1, w[1]), (j, w[0]), (j + 1, w[1]), (j + 1, w[0])] {
                        let (o, _) = ways(j as f32 / 5.0 * TAU);
                        batch.put(on(u) + o * girth(u) * 0.8, o + Vec3::Y * 0.6, dim(hue(u), 0.86));
                    }
                }
            }
            continue;
        }
        // Whorl over whorl of small flowers, each with a pale lip.
        let whorls = 11;
        for w in 0..whorls {
            let u = w as f32 / whorls as f32;
            for j in 0..6 {
                let n = k * 80 + w * 6 + j;
                let (o, across) = ways((j as f32 + 0.5 * (w % 2) as f32 + 0.3 * p.r(n, 246)) / 6.0 * TAU);
                let g = girth(u);
                let from = on(u) + o * g * 0.35;
                let to = from + o * g * 1.05 + Vec3::Y * (0.018 + 0.6 * g) * (0.2 + 0.8 * u);
                let c = dim(hue(u), 0.9 + 0.3 * p.r(n, 247));
                batch.leaf(from, to, across * (0.35 * g + 0.004 * s), o + Vec3::Y * 0.7, dim(c, 0.8), blend(c, hex(0xcfc4f2), 0.28));
            }
        }
    }
    if !near {
        for k in 0..9 {
            let r = |n: u32| p.r(k, 250 + n);
            let (out, across) = ways((k as f32 + r(0)) / 9.0 * TAU);
            let far = (0.22 + 0.14 * r(1)) * s;
            let tip = p.at + out * far + Vec3::Y * (0.05 + 0.10 * r(2)) * s;
            let c = dim(leaf, 0.62 + 0.14 * r(3));
            batch.leaf(p.at + Vec3::Y * 0.10 * s, tip, across * 0.085 * s, Vec3::Y + out * 0.3, dim(c, 0.7), c);
        }
        return;
    }
    // Leaves like open hands, each on a stalk of its own.
    for k in 0..15 {
        let r = |n: u32| p.r(k, 430 + n);
        let turn = (k as f32 + r(0)) * 2.4;
        let (out, _) = ways(turn);
        let far = (0.08 + 0.25 * r(1)) * s;
        let palm = p.at + out * far + Vec3::Y * (0.11 + 0.20 * r(2)) * s;
        batch.stalk(p.at, palm, 0.006 * s, dim(leaf, 0.55), dim(leaf, 0.8));
        let c = dim(leaf, 0.85 + 0.3 * r(3));
        for j in 0..8 {
            let (o, side) = ways(turn + (j as f32 + 0.5) / 8.0 * TAU);
            let long = (0.075 + 0.02 * o.dot(out)) * s;
            // Cupped, and tilted out to the light.
            let tip = palm + o * long + Vec3::Y * long * (0.30 - 0.35 * o.dot(out));
            batch.leaf(palm, tip, side * long * 0.17, Vec3::Y + out * 0.25 - o * 0.2, dim(c, 0.8), blend(c, hex(0xa6b478), 0.35));
        }
    }
}

/// A shuttlecock of fronds, each arching over to its tip.
fn fern(batch: &mut Batch, p: &Plant, near: bool) {
    let s = p.s;
    for k in 0..11 {
        let r = |n: u32| p.r(k, 250 + n);
        let (out, side) = ways((k as f32 + r(0)) / 11.0 * TAU);
        let long = (0.38 + 0.24 * r(1)) * s;
        let arch = |u: f32| p.at + out * long * u + Vec3::Y * long * (1.45 * u - 1.2 * u * u);
        let leaf = blend(hex(0x40602a), hex(0x82973f), r(2));
        // Broadest a third of the way out.
        let wide = |u: f32| long * 0.30 * (u * 3.2).min(1.0) * (1.08 - u).max(0.0).powf(0.7);
        if !near {
            for w in [0.1, 0.4, 0.75, 1.05].windows(2) {
                for (sign, light) in [(-1.0, 0.72), (1.0, 0.6)] {
                    let edge = |u: f32| arch(u) + side * sign * wide(u) * 0.62 - Vec3::Y * wide(u) * 0.35;
                    for (at, u) in [(arch(w[0]), w[0]), (edge(w[0]), w[0]), (edge(w[1]), w[1]), (arch(w[0]), w[0]), (edge(w[1]), w[1]), (arch(w[1]), w[1])] {
                        batch.put(at, Vec3::Y + side * sign * 0.4, dim(leaf, light * (0.65 + 0.4 * u)));
                    }
                }
            }
            continue;
        }
        for j in 0..13 {
            let u = 0.14 + 0.88 * j as f32 / 13.0;
            let from = arch(u) + Vec3::Y * 0.004;
            let on = (arch(u + 0.05) - from).normalize_or(out);
            let c = dim(leaf, 0.92 + 0.2 * u);
            for sign in [-1.0, 1.0] {
                let tip = from + side * sign * wide(u) + on * wide(u) * 0.35 - Vec3::Y * wide(u) * 0.3;
                batch.leaf(from, tip, on * long * 0.027, Vec3::Y + side * sign * 0.35, dim(c, 0.75), blend(c, hex(0xa9b65c), 0.3));
            }
        }
    }
}

/// Putchki, the cow parsnip: broad ragged leaves, and over them stout stems
/// that branch into flat plates of small white flowers.
fn putchki(batch: &mut Batch, p: &Plant, near: bool) {
    let s = p.s;
    for k in 0..6 {
        let r = |n: u32| p.r(k, 253 + n);
        let turn = (k as f32 + r(0)) / 6.0 * TAU;
        let (out, _) = ways(turn);
        let hub = p.at + out * (0.12 + 0.12 * r(2)) * s + Vec3::Y * (0.16 + 0.26 * r(1)) * s;
        let leaf = blend(hex(0x4f6e2e), hex(0x7b9443), p.r(k, 440));
        if !near {
            batch.stalk(p.at, hub, 0.018 * s, dim(leaf, 0.6), dim(leaf, 0.85));
        }
        // Three lobes, and close to, the teeth along them.
        for (j, (bend, long)) in [(0.0, 0.32), (-1.15, 0.24), (1.15, 0.24)].into_iter().enumerate() {
            let (o, side) = ways(turn + bend);
            let tip = hub + o * long * s - Vec3::Y * (0.03 + 0.08 * p.r(k * 3 + j as i32, 441)) * s;
            let light = Vec3::Y + o * 0.35;
            if !near {
                batch.leaf(hub, tip, side * long * 0.34 * s, light, dim(leaf, 0.72), leaf);
                continue;
            }
            for n in 0..4 {
                let u = 0.18 + 0.2 * n as f32;
                let from = hub.lerp(tip, u) + Vec3::Y * 0.004;
                for sign in [-1.0, 1.0] {
                    let to = from + (side * sign * 0.42 + o * 0.42) * long * s * (0.95 - 0.7 * u);
                    batch.leaf(from, to, o * long * 0.09 * s, light + side * sign * 0.3, dim(leaf, 0.85), blend(leaf, hex(0x9db45c), 0.4));
                }
            }
        }
    }
    let stem = hex(0x7f8f49);
    for k in 0..3 {
        let r = |n: u32| p.r(k, 256 + n);
        let turn = (k as f32 + 0.7 * r(0)) / 3.0 * TAU;
        let (out, _) = ways(turn);
        let tall = (0.66 + 0.46 * r(1)) * s;
        let fork = p.at + out * 0.08 * s + Vec3::Y * tall * 0.86;
        let wide = (0.12 + 0.07 * r(2)) * s;
        let top = p.at + out * 0.13 * s + Vec3::Y * tall;
        // The head is a shallow dome of smaller heads, each on a ray.
        let head = |a: f32, u: f32| top + ways(a).0 * wide * u + Vec3::Y * (0.035 * s * (1.0 - u * u));
        let cream = |n: i32| blend(hex(0xf3f0e0), hex(0xd3d6ae), 0.7 * p.r(n, 259));
        if !near {
            batch.stalk(p.at, fork, 0.024 * s, dim(stem, 0.6), stem);
            for j in 0..5 {
                batch.stalk(fork, head(turn + j as f32 / 5.0 * TAU, 0.7) - Vec3::Y * 0.01, 0.007 * s, stem, dim(stem, 1.15));
            }
            for j in 0..9 {
                let c = dim(cream(k * 9 + j), 0.86);
                batch.put(head(0.0, 0.0), Vec3::Y, c);
                for j in [j, j + 1] {
                    let a = j as f32 / 9.0 * TAU;
                    batch.put(head(a, 0.78 + 0.2 * p.r(k * 9 + j % 9, 442)), Vec3::Y + ways(a).0 * 0.3, dim(c, 0.93));
                }
            }
            continue;
        }
        for j in 0..17 {
            let n = k * 17 + j;
            let at = head(j as f32 * 2.4 + turn, ((j as f32 + 0.5) / 17.0).sqrt()) + Vec3::Y * 0.010 * s;
            let size = wide * 0.24 * (0.85 + 0.3 * p.r(n, 443));
            let c = cream(n + 60);
            for q in 0..5 {
                let (o, across) = ways((q as f32 + p.r(n, 444)) / 5.0 * TAU);
                batch.leaf(at, at + o * size + Vec3::Y * 0.004, across * size * 0.42, Vec3::Y + o * 0.3, dim(c, 0.86), c);
            }
        }
    }
}

/// All the low growth in one square, measured from its corner.
pub fn grow(world: &World, at: (i32, i32), near: bool) -> Option<Mesh> {
    let side = if near { NEAR } else { PATCH };
    let min = Vec2::new(at.0 as f32, at.1 as f32) * side;
    let mut batch = Batch::default();
    for Tuft { kind, pos, size } in island::cover_in(world, min, min + Vec2::splat(side)) {
        let id = (pos.x * 7.0) as i32 ^ ((pos.z * 7.0) as i32).wrapping_mul(31);
        let (limp, draw): (f32, fn(&mut Batch, &Plant, bool)) = match kind {
            Growth::Tussock => (0.45, tussock),
            Growth::Lupine => (0.35, lupine),
            Growth::Heath => (0.12, heath),
            Growth::Fern => (0.38, fern),
            Growth::Putchki => (0.24, putchki),
        };
        // Lupine and heath come up a few crowns together.
        let crowns = match kind {
            Growth::Lupine => 2 + (world.scatter(1, id, 249) * 2.4) as i32,
            Growth::Heath => 2,
            _ => 1,
        };
        for k in 0..crowns {
            let mut at = pos;
            let mut s = size;
            if k > 0 {
                let r = |n: i32| world.scatter(k * 8 + n, id, 248);
                at += ways(r(0) * TAU).0 * size * (0.45 + 0.35 * r(1));
                if !world.off_road(at.x, at.z, 0.3) || world.under_house(at.x, at.z, 0.2) {
                    continue;
                }
                at.y = world.height(at.x, at.z);
                s *= 0.7 + 0.25 * r(2);
            }
            let id = id.wrapping_add(k * 9176);
            // Big enough to be missed, so none of it goes until a fair way off.
            batch.root = Some(Root { at, own: 0.35 + 0.65 * world.scatter(0, id, 249), limp });
            let turf = world.colour(at.x, at.z, &world.ground(at.x, at.z));
            draw(&mut batch, &Plant { world, id, at, s, turf }, near);
        }
    }
    batch.settle(min)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tufts_stand_on_the_ground_in_their_own_square() {
        let world = crate::test_island::new_world();
        for (at, near, side) in [((44, 26), false, PATCH), ((178, 106), true, NEAR)] {
            let mesh = grow(&world, at, near).unwrap();
            let read = |id: bevy::mesh::MeshVertexAttribute| match mesh.attribute(id).cloned() {
                Some(bevy::mesh::VertexAttributeValues::Float32x3(v)) => v.iter().map(|p| Vec3::from_array(*p)).collect::<Vec<_>>(),
                Some(bevy::mesh::VertexAttributeValues::Float32x2(v)) => v.iter().map(|p| Vec3::new(p[0], 0.0, p[1])).collect(),
                _ => panic!(),
            };
            let (points, roots, own) = (read(Mesh::ATTRIBUTE_POSITION), read(Mesh::ATTRIBUTE_UV_1), read(Mesh::ATTRIBUTE_UV_0));
            assert!(points.len() > 3000);
            for ((p, root), own) in points.iter().zip(&roots).zip(&own).step_by(97) {
                // A second crown may come up just over the line.
                let inside = |v: f32| (-1.2..=side + 1.2).contains(&v);
                assert!(inside(root.x) && inside(root.z) && p.distance(Vec3::new(root.x, p.y, root.z)) < 2.0);
                let ground = world.height(at.0 as f32 * side + root.x, at.1 as f32 * side + root.z);
                assert!((p.y - own.x - ground).abs() < 0.05, "rooted in the ground");
            }
        }
    }
}
