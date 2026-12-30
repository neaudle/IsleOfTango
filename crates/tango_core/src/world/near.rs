// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What is near a spot, without looking at anything that is not. Everything
//! that asks about the ground comes through here for its roads, burns and
//! houses, tens of thousands of times a second.

use super::{HASH_CELL, HD, HW};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::collections::BTreeMap;

/// Lists of what is near a spot. Most of the world has none, and says so
/// after one look; the rest is kept in squares, `N` to a side of each block.
#[derive(Clone)]
pub(super) struct Near<T, const N: usize> {
    block: Vec<u16>,
    /// Row by row, `N` times `N` of them.
    blocks: Vec<Vec<Vec<T>>>,
}

impl<T, const N: usize> Default for Near<T, N> {
    fn default() -> Self {
        Near { block: Vec::new(), blocks: Vec::new() }
    }
}

impl<T: Copy, const N: usize> Near<T, N> {
    /// How wide one square is, m.
    const FINE: f32 = HASH_CELL / N as f32;

    /// The squares that a box touches.
    fn squares(lo: Vec2, hi: Vec2) -> impl Iterator<Item = (usize, usize)> {
        let (a, b) = ((lo / Self::FINE).floor().max(Vec2::ZERO), (hi / Self::FINE).floor());
        let across = a.x as usize..=(b.x as usize).min(HW * N - 1);
        (a.y as usize..=(b.y as usize).min(HD * N - 1)).flat_map(move |z| across.clone().map(move |x| (x, z)))
    }

    fn put(&mut self, x: usize, z: usize, id: T) {
        self.block.resize(HW * HD, 0);
        let of = &mut self.block[z / N * HW + x / N];
        if *of == 0 {
            self.blocks.push(vec![Vec::new(); N * N]);
            *of = self.blocks.len() as u16;
        }
        self.blocks[*of as usize - 1][z % N * N + x % N].push(id);
    }

    pub fn add(&mut self, lo: Vec2, hi: Vec2, id: T) {
        for (x, z) in Self::squares(lo, hi) {
            self.put(x, z, id);
        }
    }

    pub fn at(&self, p: Vec2) -> &[T] {
        if !(p.x >= 0.0 && p.y >= 0.0) {
            return &[];
        }
        let (x, z) = ((p.x / Self::FINE) as usize, (p.y / Self::FINE) as usize);
        if x >= HW * N || z >= HD * N {
            return &[];
        }
        match self.block.get(z / N * HW + x / N) {
            None | Some(0) => &[],
            Some(&k) => &self.blocks[k as usize - 1][z % N * N + x % N],
        }
    }
}

/// Leaving a stretch out must never change which one is found.
#[test]
fn the_stretch_listed_is_the_nearest_there_is() {
    let pts: Vec<Vec3> = (0..120).map(|i| i as f32).map(|i| Vec3::new(300.0 + (i * 0.37).sin() * 40.0 + i, 0.0, 300.0 + (i * 0.37).cos() * 25.0)).collect();
    let reach = 35.0;
    let mut lines = Lines::default();
    lines.lay(7, &pts, reach, 0.0);
    let far = |p: Vec2, i: usize| {
        let (a, b) = (pts[i].xz(), pts[i + 1].xz());
        p.distance(a + (b - a) * ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0))
    };
    for k in 0..40_000 {
        let p = Vec2::new(200.0 + (k % 200) as f32 * 1.63, 200.0 + (k / 200) as f32 * 1.03);
        let nearest = (0..pts.len() - 1).map(|i| far(p, i)).fold(f32::MAX, f32::min);
        let listed = lines.at(p).iter().map(|s| far(p, s.1 as usize)).fold(f32::MAX, f32::min);
        assert!(nearest > reach || nearest == listed, "{nearest} m away at {p}, listed {listed}");
    }
}

/// Which stretches of which line: a road's or a burn's.
pub(super) type Lines = Near<(u16, u16), 8>;

impl Lines {
    /// Lay a line down. A square lists only the stretches of it that could
    /// be the nearest to somewhere inside, or no more than `slack` further
    /// than that, out to `reach` from the line.
    pub fn lay(&mut self, line: u16, pts: &[Vec3], reach: f32, slack: f32) {
        // From the middle of a square to its corner, and a little for rounding.
        let corner = Self::FINE * std::f32::consts::FRAC_1_SQRT_2 + 0.01;
        let mut found: BTreeMap<(usize, usize), Vec<(u16, f32)>> = BTreeMap::new();
        for (i, w) in pts.windows(2).enumerate() {
            let (a, b) = (w[0].xz(), w[1].xz());
            for (x, z) in Self::squares(a.min(b) - reach, a.max(b) + reach) {
                let middle = Vec2::new(x as f32 + 0.5, z as f32 + 0.5) * Self::FINE;
                let ab = b - a;
                let d = middle.distance(a + ab * ((middle - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0));
                if d <= reach + corner {
                    found.entry((z, x)).or_default().push((i as u16, d));
                }
            }
        }
        for ((z, x), stretches) in found {
            let nearest = stretches.iter().map(|s| s.1).fold(f32::MAX, f32::min);
            for (i, _) in stretches.into_iter().filter(|s| s.1 <= nearest + corner * 2.0 + slack) {
                self.put(x, z, (line, i));
            }
        }
    }
}
