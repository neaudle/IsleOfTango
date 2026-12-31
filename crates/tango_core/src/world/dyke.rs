// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Walls that nobody built. Rock came up a crack in the land and set harder
//! than what was round it, and since then the rest has worn away. So one goes
//! dead straight, uphill and down, as high above the ground as it says
//! wherever that is, and stops short where it has broken.

use super::{CELL, GD, GW};
use crate::noise::{fbm, mix, smoothstep};
use glam::Vec2;
use std::collections::BTreeMap;

pub struct Dyke {
    /// Along the top: x, z, half how wide and how far it stands above the ground, m.
    pub line: Vec<(f32, f32, f32, f32)>,
    /// How far out its sides take to come down, m. The land has a point every `CELL`.
    pub side: f32,
    /// How much of its height has gone in places, 0..1. 0 can be driven along.
    pub broken: f32,
    /// How bare it is: 1 black rock .. 0 grown over.
    pub bare: f32,
}

impl Dyke {
    /// How far it stands above the ground here, and how much of it shows.
    fn shape(&self, p: Vec2, seed: u32) -> (f32, f32) {
        let nearest = self
            .line
            .windows(2)
            .map(|w| {
                let (a, b) = (Vec2::new(w[0].0, w[0].1), Vec2::new(w[1].0, w[1].1));
                let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
                (p.distance(a + (b - a) * t) - mix(w[0].2, w[1].2, t), mix(w[0].3, w[1].3, t))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((out, up)) = nearest.filter(|n| n.0 < self.side) else { return (0.0, 0.0) };
        let there = 1.0 - smoothstep(0.0, self.side, out);
        let gone = self.broken * smoothstep(-0.25, 0.35, fbm(p.x / 19.0, p.y / 19.0, 2, seed ^ 91));
        (up * (1.0 - gone) * there, smoothstep(0.1, 0.5, there) * self.bare * smoothstep(0.5, 4.0, up))
    }
}

/// Stand them on the finished land. `crust` is told how much bare rock that makes.
pub(super) fn stand(base: &mut [f32], crust: &mut [f32], dykes: &[Dyke], seed: u32) {
    // Where two meet the higher one counts, so that one can be a ramp up to another.
    let mut up = BTreeMap::<usize, (f32, f32)>::new();
    for dyke in dykes {
        let ends = |sign: f32| dyke.line.iter().map(move |&(x, z, half, _)| Vec2::new(x, z) + sign * (half + dyke.side));
        let (low, high) = (ends(-1.0).reduce(Vec2::min).unwrap(), ends(1.0).reduce(Vec2::max).unwrap());
        let (low, high) = ((low / CELL).max(Vec2::ZERO).as_uvec2(), (high / CELL).ceil().as_uvec2());
        for iz in low.y as usize..=(high.y as usize).min(GD - 1) {
            for ix in low.x as usize..=(high.x as usize).min(GW - 1) {
                let (h, shows) = dyke.shape(Vec2::new(ix as f32, iz as f32) * CELL, seed);
                let best = up.entry(iz * GW + ix).or_default();
                if h > best.0 {
                    *best = (h, shows);
                }
            }
        }
    }
    for (k, (h, shows)) in up {
        base[k] += h;
        crust[k] = crust[k].max(shows);
    }
}
