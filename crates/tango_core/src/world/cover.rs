// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What will grow where. Rain runs down off the land and gathers; the wind
//! comes in from the west and is stopped by hills. Those two things and the
//! height decide the rest: bog where water stands, long grass where it
//! seeps, trees in the lee, heath where it is dry and lichen on the tops.
//!
//! Everything that wants to know what the wild ground is like asks for its
//! `Habitat`: what the wheels sink into, the ground's colour, the grass and
//! flowers, the thickets and groves, and the map. A new plant should too, so
//! that it turns up in country the player can learn to recognise.

use super::{Burn, CELL, GD, GW, Lake, World};
use crate::noise::{fbm, mix, smoothstep};
use glam::{Vec2, Vec3Swizzles};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// East of here is sheep country: grazed short, with no seedling left alone
/// long enough to be a tree.
const GRAZED: f32 = 4400.0;

/// How the wild ground is at a point. The five kinds of country are shares,
/// 0..1, each on its own; where all are low it is plain tundra grass.
#[derive(Clone, Copy, Debug, Default)]
pub struct Habitat {
    /// How much water comes by: 0 on a dry rise, 1 where a stream would run.
    pub wet: f32,
    /// How well hills keep the west wind off: 0 on a crest, 1 in a deep gully.
    pub lee: f32,
    /// Level ground that water stands in.
    pub bog: f32,
    /// Long green grass and flowers, fed by seeping water.
    pub meadow: f32,
    /// Crowberry, bilberry and heather on thin dry soil.
    pub heath: f32,
    /// Lichen and grit, too high or too windy for much else.
    pub fell: f32,
    /// Spruce and alder in the shelter of a valley.
    pub wood: f32,
}

/// The lie of the water and the wind over the whole world, a cell at a time.
#[derive(Default)]
pub struct Cover {
    wet: Vec<f32>,
    lee: Vec<f32>,
}

impl Cover {
    pub(super) fn survey(base: &[f32], slope: &[f32], lakes: &[Lake], burns: &[Burn]) -> Cover {
        let mut wet = drainage(base, slope);
        // The burns run where they were laid, which is not always where the
        // land alone would send them. Lakes keep their shores damp too.
        let mut soak = |at: Vec2, full: f32, reach: f32| {
            let span = |v: f32, n: usize| (((v - reach) / CELL).max(0.0) as usize, (((v + reach) / CELL) as usize + 1).min(n - 1));
            let ((x0, x1), (z0, z1)) = (span(at.x, GW), span(at.y, GD));
            for iz in z0..=z1 {
                for ix in x0..=x1 {
                    let d = at.distance(Vec2::new(ix as f32, iz as f32) * CELL);
                    let w = &mut wet[iz * GW + ix];
                    *w = w.max(0.85 * (1.0 - smoothstep(full, reach, d)));
                }
            }
        };
        for p in burns.iter().flat_map(|b| b.pts.iter().step_by(2)) {
            soak(p.xz(), 6.0, 34.0);
        }
        for lake in lakes {
            soak(lake.centre, lake.radius, lake.radius + 30.0);
        }
        Cover { wet, lee: shelter(base) }
    }

    fn read(grid: &[f32], x: f32, z: f32) -> f32 {
        if grid.is_empty() {
            return 0.0;
        }
        let (gx, gz) = ((x / CELL).clamp(0.0, GW as f32 - 1.001), (z / CELL).clamp(0.0, GD as f32 - 1.001));
        let (i, k) = (gx as usize, gz as usize);
        let (fx, fz) = (gx - i as f32, gz - k as f32);
        let at = |i: usize, k: usize| grid[k * GW + i];
        mix(mix(at(i, k), at(i + 1, k), fx), mix(at(i, k + 1), at(i + 1, k + 1), fx), fz)
    }
}

const ROUND: [(i32, i32); 8] = [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)];

pub(super) fn beside(k: usize) -> impl Iterator<Item = (usize, f32)> + Clone {
    let (x, z) = ((k % GW) as i32, (k / GW) as i32);
    ROUND.iter().filter(move |(dx, dz)| (0..GW as i32).contains(&(x + dx)) && (0..GD as i32).contains(&(z + dz))).map(move |(dx, dz)| {
        (((z + dz) as usize) * GW + (x + dx) as usize, if dx * dz == 0 { CELL } else { CELL * std::f32::consts::SQRT_2 })
    })
}

/// How high water would stand on every cell of land, and those cells in order
/// up from the shore. Water in a hollow stands until it is level with the
/// lip, so each cell is at least as high as its way out.
pub(super) fn flood(base: &[f32]) -> (Vec<f32>, Vec<usize>) {
    let mut level = vec![f32::NAN; GW * GD];
    let mut next: BinaryHeap<Reverse<(i32, usize)>> = BinaryHeap::new();
    let mm = |h: f32| (h * 1000.0) as i32;
    for k in 0..GW * GD {
        if base[k] <= 0.0 {
            level[k] = 0.0;
            if beside(k).any(|(n, _)| base[n] > 0.0) {
                next.push(Reverse((0, k)));
            }
        }
    }
    let mut order = Vec::new();
    while let Some(Reverse((_, k))) = next.pop() {
        order.push(k);
        for (n, _) in beside(k) {
            if level[n].is_nan() {
                level[n] = base[n].max(level[k] + 0.002);
                next.push(Reverse((mm(level[n]), n)));
            }
        }
    }
    (level, order)
}

/// Rain falls everywhere alike and runs downhill to the sea. How much passes
/// through a cell, and how slowly, is how wet it is.
fn drainage(base: &[f32], slope: &[f32]) -> Vec<f32> {
    let (level, order) = flood(base);
    // Down from the tops, shared out among the ways down.
    let mut through = vec![1.0f32; GW * GD];
    for &k in order.iter().rev().filter(|&&k| base[k] > 0.0) {
        let falls = beside(k).map(|(n, far)| (n, ((level[k] - level[n]) / far).max(0.0).powf(1.3)));
        let all: f32 = falls.clone().map(|(_, f)| f).sum();
        if all > 0.0 {
            for (n, fall) in falls {
                through[n] += through[k] * fall / all;
            }
        }
    }
    let mut wet = vec![0.0; GW * GD];
    for &k in &order {
        let stands = smoothstep(0.1, 0.8, level[k] - base[k]);
        wet[k] = smoothstep(4.2, 9.2, (through[k] * CELL / (slope[k] + 0.04)).ln()).max(stands);
    }
    // It seeps out to either side of where it runs.
    for _ in 0..2 {
        let from = wet.clone();
        for &k in &order {
            wet[k] = from[k] * 0.4 + beside(k).map(|(n, _)| from[n]).sum::<f32>() * 0.075;
        }
    }
    wet
}

/// How far the land to the west stands up against the sky, and how much of
/// a hollow the spot is in itself.
fn shelter(base: &[f32]) -> Vec<f32> {
    let mut lee = vec![0.0; GW * GD];
    let at = |x: i32, z: i32| base[z.clamp(0, GD as i32 - 1) as usize * GW + x.clamp(0, GW as i32 - 1) as usize];
    for (k, lee) in lee.iter_mut().enumerate().filter(|(k, _)| base[*k] > 0.0) {
        let (x, z, h) = ((k % GW) as i32, (k / GW) as i32, base[k]);
        let sky = |dz: f32| [3.0f32, 6.0, 12.0, 24.0, 45.0].iter().map(|&d| (at(x - d as i32, z + (d * dz) as i32) - h) / (d * CELL)).fold(0.0, f32::max);
        let west = (sky(-0.5) + sky(0.0) * 2.0 + sky(0.5)) / 4.0;
        let hollow = ROUND.iter().map(|(dx, dz)| at(x + dx * 5, z + dz * 5)).sum::<f32>() / 8.0 - h;
        *lee = (0.65 * smoothstep(0.02, 0.3, west) + 0.55 * smoothstep(-1.5, 6.0, hollow)).min(1.0);
    }
    lee
}

impl World {
    /// What the land and the weather make of a spot. Round a settlement it
    /// has long been drained and mown.
    pub fn habitat(&self, x: f32, z: f32) -> Habitat {
        if self.bench.is_some() {
            return Habitat::default();
        }
        self.habitat_of(x, z, self.base_at(x, z), self.slope_at(x, z))
    }

    /// How wet a spot is, how much of it is kept drained, and the lobes that
    /// plants spread in, a little past where they do best.
    fn wetness(&self, x: f32, z: f32) -> (f32, f32, f32) {
        let lobe = fbm(x / 31.0, z / 31.0, 3, self.seed ^ 32);
        let wet = (Cover::read(&self.cover.wet, x, z) + 0.16 * lobe).clamp(0.0, 1.0);
        let kept = self.dry.iter().map(|(c, r)| 1.0 - smoothstep(r - 12.0, r + 35.0, c.distance(Vec2::new(x, z)))).fold(0.0, f32::max);
        (mix(wet, wet.min(0.4), kept), kept, lobe)
    }

    fn bog_on(wet: f32, h: f32, slope: f32) -> f32 {
        smoothstep(0.56, 0.62, wet) * (1.0 - smoothstep(0.1, 0.14, slope)) * smoothstep(2.4, 3.2, h) * (1.0 - smoothstep(160.0, 185.0, h))
    }

    /// The bog alone, for everybody who only asks what is underfoot.
    pub(super) fn bog_of(&self, x: f32, z: f32, h: f32, slope: f32) -> f32 {
        Self::bog_on(self.wetness(x, z).0, h, slope)
    }

    fn habitat_of(&self, x: f32, z: f32, h: f32, slope: f32) -> Habitat {
        let (wet, kept, lobe) = self.wetness(x, z);
        let lee = Cover::read(&self.cover.lee, x, z);
        let grazed = x > GRAZED;
        let bog = Self::bog_on(wet, h, slope);
        // Shelter lets everything climb higher.
        let up = h + 45.0 * lobe - 90.0 * (lee - 0.4);
        let fell = smoothstep(130.0, 260.0, up).max(0.7 * smoothstep(50.0, 130.0, up) * (1.0 - smoothstep(0.05, 0.3, lee)));
        // Whoever first planted the groves did not get to every valley.
        let planted = smoothstep(-0.02, 0.1, fbm(x / 210.0, z / 210.0, 2, self.seed ^ 86));
        let wood = if grazed {
            0.0
        } else {
            smoothstep(0.42, 0.56, lee + 0.25 * lobe) * planted * smoothstep(5.0, 9.0, h) * (1.0 - smoothstep(95.0, 150.0, h)) * (1.0 - smoothstep(0.5, 0.65, slope)) * (1.0 - bog) * (1.0 - kept)
        };
        let meadow = smoothstep(0.2, 0.62, wet + if grazed { 0.08 } else { 0.0 }) * (1.0 - fell) * (1.0 - bog);
        let thin = smoothstep(0.06, 0.32, slope).max(smoothstep(35.0, 110.0, h)).max(0.6 * (1.0 - smoothstep(0.1, 0.4, lee)));
        let heath = (1.0 - smoothstep(0.14, 0.4, wet)) * thin * (1.0 - fell) * if grazed { 0.35 } else { 1.0 };
        Habitat { wet, lee, bog, meadow, heath, fell, wood }
    }
}
