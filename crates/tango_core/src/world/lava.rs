// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Land that came after the rest: what ran, slid or was thrown out over the
//! hills once the rain had shaped them. It only ever adds, so it goes on last
//! and can make new shore out of the sea.

use super::{CELL, GD, GW};
use crate::noise::{fbm, mix, ridged, smoothstep};
use glam::Vec2;

/// A tongue of something that ran downhill and stopped: lava, the heap below a
/// landslide, or an old flow that has long been turf with a cliff round it.
pub struct Flow {
    /// Down the middle: x, z, half how wide and how high its top is, m.
    pub line: Vec<(f32, f32, f32, f32)>,
    /// How far out its edge takes to come down, m.
    pub side: f32,
    /// How far the edge wanders in and out, and how high the heaps on top are, m.
    pub ragged: f32,
    pub heaps: f32,
    /// How bare it is: 1 black rock .. 0 grown over.
    pub bare: f32,
}

/// A cone of cinders round a vent, broken down on the side the lava left by.
pub struct Cinders {
    pub vent: Vec2,
    /// How far out the rim is and how high that stands, m.
    pub rim: f32,
    pub top: f32,
    /// How far the bowl goes down inside it, m.
    pub bowl: f32,
    /// A spot out past the gap, and how high the ground is there.
    pub gap: (Vec2, f32),
}

/// How steep loose cinders lie, and how far from the vent any fell, m.
const REPOSE: f32 = 0.53;
const THROWN: f32 = 190.0;

/// The higher of two heights, with the corner where they meet filled in.
fn over(a: f32, b: f32, fill: f32) -> f32 {
    let t = (0.5 + 0.5 * (a - b) / fill).clamp(0.0, 1.0);
    mix(b, a, t) + fill * t * (1.0 - t) * 0.5
}

impl Flow {
    /// The height here, and how much of this shows.
    fn shape(&self, p: Vec2, land: f32, seed: u32) -> (f32, f32) {
        let nearest = self
            .line
            .windows(2)
            .map(|w| {
                let (a, b) = (Vec2::new(w[0].0, w[0].1), Vec2::new(w[1].0, w[1].1));
                let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
                (p.distance(a + (b - a) * t) - mix(w[0].2, w[1].2, t), mix(w[0].3, w[1].3, t))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((out, top)) = nearest.filter(|n| n.0 < self.side + self.ragged) else { return (land, 0.0) };
        let out = out + self.ragged * fbm(p.x / 48.0, p.y / 48.0, 3, seed ^ 27);
        let there = 1.0 - smoothstep(0.0, self.side, out);
        if there <= 0.0 {
            return (land, 0.0);
        }
        // It wrinkled as it slowed, and sank where it ran on underneath.
        let heap = self.heaps * (2.0 * ridged(p.x / 46.0, p.y / 46.0, 3, seed ^ 28) - 1.0) * smoothstep(6.0, -14.0, out);
        let raised = over(top + heap, land, 5.0);
        // Where the hill was higher already it went round.
        let shows = smoothstep(0.02, 0.3, there) * smoothstep(-9.0, -1.0, top + heap - land);
        (mix(land, raised, there), shows * self.bare)
    }
}

impl Cinders {
    fn shape(&self, p: Vec2, land: f32, seed: u32) -> (f32, f32) {
        let from = p - self.vent;
        let d = from.length() + 7.0 * fbm(p.x / 40.0, p.y / 40.0, 2, seed ^ 29);
        if d > THROWN {
            return (land, 0.0);
        }
        let mut h = if d < self.rim {
            self.top - self.bowl * (1.0 - (d.max(0.0) / self.rim).powi(2))
        } else {
            self.top - (d - self.rim) * REPOSE
        };
        // The way out for the lava, no wider than it needed.
        let way = self.gap.0 - self.vent;
        let (far, way) = (way.length(), way.normalize());
        let along = from.dot(way);
        if along > 0.0 {
            // It carried off whatever fell in front of it, wider the further it got.
            let floor = mix(self.top - self.bowl, self.gap.1, along / far);
            h = h.min(floor + (from.perp_dot(way).abs() - 15.0 - 0.3 * along).max(0.0) * 0.75);
        }
        let shows = smoothstep(-5.0, 2.0, h - land) * (1.0 - smoothstep(THROWN - 40.0, THROWN, d));
        (over(h, land, 6.0), shows)
    }
}

/// Put all of it on the land. What comes back says what the ground is made of
/// in each cell: up to 1 where it is lava, down to -1 where it is cinders.
pub(super) fn cover(base: &mut [f32], flows: &[Flow], cinders: &[Cinders], seed: u32) -> Vec<f32> {
    let mut made = vec![0.0f32; base.len()];
    let mut lay = |low: Vec2, high: Vec2, tone: f32, shape: &dyn Fn(Vec2, f32) -> (f32, f32)| {
        let (low, high) = ((low / CELL).max(Vec2::ZERO).as_uvec2(), (high / CELL).ceil().as_uvec2());
        for iz in low.y as usize..=(high.y as usize).min(GD - 1) {
            for ix in low.x as usize..=(high.x as usize).min(GW - 1) {
                let k = iz * GW + ix;
                let (up, shows) = shape(Vec2::new(ix as f32, iz as f32) * CELL, base[k]);
                (base[k], made[k]) = (up, mix(made[k], tone, shows));
            }
        }
    };
    for cone in cinders {
        lay(cone.vent - THROWN, cone.vent + THROWN, -1.0, &|p, h| cone.shape(p, h, seed));
    }
    for flow in flows {
        let ends = |sign: f32| flow.line.iter().map(move |&(x, z, half, _)| Vec2::new(x, z) + sign * (half + flow.side + flow.ragged));
        let (low, high) = (ends(-1.0).reduce(Vec2::min).unwrap(), ends(1.0).reduce(Vec2::max).unwrap());
        lay(low, high, 1.0, &|p, h| flow.shape(p, h, seed));
    }
    made
}
