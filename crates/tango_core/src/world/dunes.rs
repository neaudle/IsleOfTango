// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Sand the wind has heaped up. It goes up slowly on the side the wind comes
//! from and lies as steep as sand will on the other, so with the wind behind
//! you every dune is a ramp, and against it every one is a wall.

use super::{CELL, GD, GW};
use crate::noise::{fbm, mix, smoothstep};
use glam::Vec2;

/// A field of dunes along a shore.
pub struct Dunes {
    /// Down the middle: x, z and half how wide, m.
    pub line: Vec<(f32, f32, f32)>,
    /// Which way the wind goes that made them.
    pub wind: Vec2,
    /// From one crest to the next, how high the best of them are, and how high
    /// the flats between them lie, m.
    pub apart: f32,
    pub high: f32,
    pub flats: f32,
}

/// Where between one hollow and the next the crest is.
const CREST: f32 = 0.7;
/// How far the edge takes to come down, m, inside the line and out.
const EDGE: (f32, f32) = (-34.0, 22.0);
const RAGGED: f32 = 16.0;
/// Sand does not blow further up a hill than this, m.
const CLIMBS: (f32, f32) = (11.0, 18.0);

impl Dunes {
    /// The height here, and how much of the ground is blown sand.
    fn shape(&self, p: Vec2, land: f32, seed: u32) -> (f32, f32) {
        let out = self
            .line
            .windows(2)
            .map(|w| {
                let (a, b) = (Vec2::new(w[0].0, w[0].1), Vec2::new(w[1].0, w[1].1));
                let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
                p.distance(a + (b - a) * t) - mix(w[0].2, w[1].2, t)
            })
            .fold(f32::MAX, f32::min);
        if out > EDGE.1 + RAGGED {
            return (land, 0.0);
        }
        let there = (1.0 - smoothstep(EDGE.0, EDGE.1, out + RAGGED * fbm(p.x / 60.0, p.y / 60.0, 3, seed ^ 87))) * (1.0 - smoothstep(CLIMBS.0, CLIMBS.1, land));
        let (down, across) = (p.dot(self.wind), p.perp_dot(self.wind));
        // Crests wander, and each comes and goes along its length.
        let wave = (down + 26.0 * fbm(p.x / 120.0, p.y / 120.0, 2, seed ^ 88)) / self.apart;
        let (n, t) = (wave.floor(), wave.fract());
        let tall = self.high * mix(0.22, 1.0, smoothstep(-0.28, 0.22, fbm(across / 75.0 + n * 7.3, n * 1.7, 2, seed ^ 89)));
        let up = if t < CREST { (t / CREST).powf(1.35) } else { 1.0 - smoothstep(CREST, 1.0, t) };
        (mix(land, land.max(self.flats), there) + tall * up * there * there, there)
    }
}

/// Blow it over the land. What comes back is how much of each cell is sand.
pub(super) fn blow(base: &mut [f32], fields: &[Dunes], seed: u32) -> Vec<f32> {
    if fields.is_empty() {
        return Vec::new();
    }
    let mut drift = vec![0.0f32; base.len()];
    for field in fields {
        let ends = |sign: f32| field.line.iter().map(move |&(x, z, half)| Vec2::new(x, z) + sign * (half + EDGE.1 + RAGGED));
        let (low, high) = (ends(-1.0).reduce(Vec2::min).unwrap(), ends(1.0).reduce(Vec2::max).unwrap());
        let (low, high) = ((low / CELL).max(Vec2::ZERO).as_uvec2(), (high / CELL).ceil().as_uvec2());
        for iz in low.y as usize..=(high.y as usize).min(GD - 1) {
            for ix in low.x as usize..=(high.x as usize).min(GW - 1) {
                let k = iz * GW + ix;
                let (h, sand) = field.shape(Vec2::new(ix as f32, iz as f32) * CELL, base[k], seed);
                (base[k], drift[k]) = (h, drift[k].max(sand));
            }
        }
    }
    drift
}
