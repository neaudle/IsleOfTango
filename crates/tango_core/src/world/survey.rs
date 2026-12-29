// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The ground as somebody drawing a map of it would put it down: how it lies
//! and what covers it, without the stones, the tussocks or anybody's wheel
//! marks, and the tops of the hills.

use super::{Surface, WORLD_D, WORLD_W, World};
use glam::{Vec2, Vec3, Vec3Swizzles};

#[derive(Clone, Copy, Debug)]
pub struct Survey {
    pub height: f32,
    /// How high a lake or the sea at high tide stands over it.
    pub water: Option<f32>,
    pub surface: Surface,
}

/// Tops nearer to each other than this are one hill, m.
const APART: f32 = 420.0;
/// How far a top stands above the ground this far round it, m.
const PROUD: f32 = 24.0;
const ROUND: f32 = 220.0;

impl World {
    pub fn survey(&self, x: f32, z: f32) -> Survey {
        if self.bench.is_some() {
            let g = self.land(x, z);
            return Survey { height: g.height, water: None, surface: g.surface };
        }
        let core = self.core(x, z);
        let level = self.high_water(x, z);
        Survey { height: core.h, water: (core.h < level).then_some(level), surface: self.classify(x, z, &core, true) }
    }

    /// The tops of the hills, highest first: x, height, z.
    pub fn summits(&self) -> Vec<Vec3> {
        const STEP: f32 = 24.0;
        let high = |p: Vec2| self.landform(p.x, p.y);
        let ring = |p: Vec2, r: f32| (0..8).map(move |k| p + Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_4) * r);
        let mut tops: Vec<Vec3> = Vec::new();
        for j in 1..(WORLD_D / STEP) as i32 {
            for i in 1..(WORLD_W / STEP) as i32 {
                let p = Vec2::new(i as f32, j as f32) * STEP;
                let h = high(p);
                if h > 40.0
                    && ring(p, STEP).chain(ring(p, ROUND)).all(|q| high(q) <= h)
                    && ring(p, ROUND).map(high).sum::<f32>() / 8.0 < h - PROUD
                {
                    tops.push(Vec3::new(p.x, h, p.y));
                }
            }
        }
        tops.sort_by(|a, b| b.y.total_cmp(&a.y));
        let mut kept: Vec<Vec3> = Vec::new();
        for top in tops {
            if kept.iter().all(|k| k.xz().distance(top.xz()) > APART) {
                kept.push(top);
            }
        }
        kept
    }
}
