// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The shape of the land before anybody lived on it. The plan in `island.rs`
//! says where the high ground is. Here that plan becomes a height for every
//! cell, and then rain runs down it for a long time and cuts the valleys
//! nobody drew.

use super::{CELL, GD, GW, Layout, cover};
use crate::noise::{fbm, mix, rand01, ridged, smoothstep};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::collections::BTreeMap;

/// How deep the sea is, away from everything.
const SEA_BED: f32 = -38.0;

/// One rounded landform added to the island: a lowland lobe, a peak, a bay.
#[derive(Clone, Copy)]
pub struct Bump {
    pub x: f32,
    pub z: f32,
    pub r: f32,
    pub h: f32,
    /// 0 = broad dome, 1 = cone with concave flanks.
    pub cone: f32,
}

/// A hill somebody has built a town up: so high at each distance from the sea,
/// in shelves with banks between them. The land it was cut from still shows a
/// little through it.
pub struct Hillside {
    pub centre: Vec2,
    /// It is all this shape so far out from the middle, and none past `foot`.
    pub reach: f32,
    pub foot: f32,
    /// How far north the shore has gone at `reach` either side, m.
    pub bow: f32,
    /// How far the sea has eaten in and out of its edge, m.
    pub ragged: f32,
    /// Up from the sea: z, and how high the ground is there.
    pub up: Vec<(f32, f32)>,
}

/// How much of what was there before a hillside keeps, and the most that can come to, m.
const KEPT: f32 = 0.2;
const LUMP: f32 = 1.8;

impl Hillside {
    pub(super) fn shape(&self, p: Vec2, land: f32) -> f32 {
        let bite = if self.ragged > 0.0 { self.ragged * fbm(p.x / 34.0, p.y / 34.0, 3, 26) } else { 0.0 };
        let much = 1.0 - smoothstep(self.reach, self.foot, p.distance(self.centre) + bite);
        if much <= 0.0 {
            return land;
        }
        let z = p.y + self.bow * ((p.x - self.centre.x) / self.reach).powi(2);
        let (lowest, highest) = (self.up[0], self.up[self.up.len() - 1]);
        let between = self.up.windows(2).find(|w| z <= w[0].0 && z > w[1].0);
        let h = match between {
            Some(w) => mix(w[0].1, w[1].1, (w[0].0 - z) / (w[0].0 - w[1].0)),
            None if z > lowest.0 => lowest.1,
            None => highest.1,
        };
        // The shore stays where it was put.
        let lump = ((land - h) * KEPT).clamp(-LUMP, LUMP) * smoothstep(3.0, 14.0, h);
        mix(land, h + lump, much)
    }
}

/// Fresh water standing above the sea. It is dug to hold what is in it: a
/// little way out from its shore the ground is never below its brim.
#[derive(Clone, Copy, Debug)]
pub struct Lake {
    pub centre: Vec2,
    pub r: f32,
    pub level: f32,
    pub deep: f32,
}

/// How far a lake's shore wanders in and out, against its radius, and how
/// wide the ground round it is that was dug with it, m.
const WANDER: f32 = 0.22;
const BRIM: f32 = 45.0;

impl Lake {
    /// Whether a spot is near enough that water below the brim is this lake's.
    pub fn holds(&self, p: Vec2) -> bool {
        p.distance_squared(self.centre) < self.reach().powi(2)
    }

    /// Past every bit of its shore.
    pub fn reach(&self) -> f32 {
        self.r * (1.0 + WANDER * 0.6) + 6.0
    }

    fn shape(&self, p: Vec2, land: f32, seed: u32) -> f32 {
        let d = p.distance(self.centre);
        if d > self.r * (1.0 + WANDER) + BRIM {
            return land;
        }
        let d = d + self.r * WANDER * fbm(p.x / 75.0, p.y / 75.0, 3, seed ^ 24).clamp(-0.6, 0.6);
        let t = d / self.r;
        if t < 1.0 {
            return self.level - self.deep * (1.0 - t * t);
        }
        mix(self.level + (d - self.r) * 0.06, land.max(self.level + 1.4), smoothstep(self.r, self.r + BRIM * 0.7, d))
    }
}

/// The burnt-out top of a volcano: a bowl to hold a lake, and a rim that is
/// so high and so far out in each direction.
pub struct Crater {
    pub centre: Vec2,
    /// How far from the middle the walls stand up from, m, and how high that is.
    pub floor: f32,
    pub level: f32,
    /// Round the rim: degrees clockwise from east, how high, how far out.
    /// In order, and it comes round again.
    pub rim: Vec<(f32, f32, f32)>,
    /// Where the outside of it has become the land it stands on.
    pub foot: f32,
}

/// Half the width of the top of a crater's rim, m, and how high the wind has
/// drifted it up along the inner edge, where the rim is any height at all.
/// Without that everybody who drives round it ends up in the lake.
const CREST: f32 = 20.0;
const DRIFT: f32 = 4.5;

impl Crater {
    fn rim_at(&self, degrees: f32) -> (f32, f32) {
        let k = self.rim.iter().position(|r| r.0 > degrees).unwrap_or(0);
        let (a, b) = (self.rim[(k + self.rim.len() - 1) % self.rim.len()], self.rim[k]);
        let t = (degrees - a.0).rem_euclid(360.0) / (b.0 - a.0).rem_euclid(360.0);
        (mix(a.1, b.1, t), mix(a.2, b.2, t))
    }

    fn shape(&self, p: Vec2, land: f32, seed: u32) -> f32 {
        let from = p - self.centre;
        let d = from.length();
        if d >= self.foot {
            return land;
        }
        let (top, out) = self.rim_at(from.y.atan2(from.x).to_degrees().rem_euclid(360.0));
        let crag = ridged(p.x / 75.0, p.y / 75.0, 4, seed ^ 23) - 0.5;
        let edge = DRIFT * (-((d - out + CREST) / 9.0).powi(2)).exp() * smoothstep(12.0, 45.0, top - self.level);
        edge + if d < out - CREST {
            // Scree at the foot of the wall, and bare rock standing above.
            let t = ((d - self.floor) / (out - CREST - self.floor)).max(0.0);
            self.level + (top - self.level) * (t.powf(1.5) + crag * 2.0 * t * t * (1.0 - t))
        } else {
            let t = ((d - out - CREST) / (self.foot - out - CREST)).max(0.0);
            mix(top, land, mix(t, smoothstep(0.0, 1.0, t), 0.6)) + crag * 240.0 * t * (1.0 - t)
        }
    }
}

/// A valley that ice went down: a broad floor, so high all along the way, and
/// sides that get steeper as they go up. It only ever takes away.
pub struct Vale {
    /// Down the middle: x, z, how high the floor is and half how wide, m.
    pub line: Vec<(f32, f32, f32, f32)>,
}

impl Vale {
    fn shape(&self, p: Vec2, land: f32, seed: u32) -> f32 {
        let nearest = self
            .line
            .windows(2)
            .map(|w| {
                let (a, b) = (Vec2::new(w[0].0, w[0].1), Vec2::new(w[1].0, w[1].1));
                let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
                (p.distance(a + (b - a) * t), mix(w[0].2, w[1].2, t), mix(w[0].3, w[1].3, t))
            })
            .min_by(|a, b| (a.0 - a.2).total_cmp(&(b.0 - b.2)));
        let Some((d, floor, half)) = nearest else { return land };
        let up = (d - half).max(0.0);
        let side = floor + 2.5 * fbm(p.x / 55.0, p.y / 55.0, 3, seed ^ 25) + d * 0.02 + up * 0.15 + up * up / 170.0;
        // Whichever is lower, with the corner where they meet worn off.
        let gap = (0.5 + 0.5 * (side - land) / 14.0).clamp(0.0, 1.0);
        mix(side, land, gap) - 14.0 * gap * (1.0 - gap)
    }
}

/// A crack right through a hill, open at both ends, with a level floor
/// between walls. Like a vale it only ever takes away.
pub struct Cleft {
    /// Down the middle: x, z and how high the floor is.
    pub line: Vec<(f32, f32, f32)>,
    /// Half how wide the floor is, and how far the walls lean back over
    /// `WALL` m of height. The land has a point every `CELL`, so less than one of
    /// those comes out as a row of pits.
    pub half: f32,
    pub side: f32,
}

/// How high a cleft's walls go before they lie back like any other hill, m.
const WALL: f32 = 30.0;

impl Cleft {
    fn shape(&self, p: Vec2, land: f32, seed: u32) -> f32 {
        let nearest = self
            .line
            .windows(2)
            .map(|w| {
                let (a, b) = (Vec2::new(w[0].0, w[0].1), Vec2::new(w[1].0, w[1].1));
                let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
                (p.distance(a + (b - a) * t), mix(w[0].2, w[1].2, t))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((d, floor)) = nearest.filter(|n| n.0 < 120.0) else { return land };
        let out = (d - self.half).max(0.0);
        // The top of the wall is broken; the foot of it keeps to the line.
        let crag = 1.0 + 0.5 * fbm(p.x / 30.0, p.y / 30.0, 2, seed ^ 38);
        let wall = WALL * (out / self.side) * crag;
        land.min(floor + if wall > WALL { WALL + (wall - WALL) * 0.6 } else { wall })
    }
}

fn bump_height(b: &Bump, p: Vec2) -> f32 {
    let d = p.distance(Vec2::new(b.x, b.z)) / b.r;
    if d >= 1.0 {
        return 0.0;
    }
    let dome = (1.0 - d * d).powi(2);
    let cone = (1.0 - d).powf(1.7);
    b.h * mix(dome, cone, b.cone)
}

fn raw_height(layout: &Layout, seed: u32, x: f32, z: f32) -> f32 {
    // Warp the plan so coasts and ridges wander instead of following circles.
    let wx = x + 110.0 * fbm(x / 520.0, z / 520.0, 3, seed ^ 11);
    let wz = z + 110.0 * fbm(x / 520.0 + 40.0, z / 520.0 - 17.0, 3, seed ^ 12);
    let wx = wx + 34.0 * fbm(x / 170.0, z / 170.0, 3, seed ^ 13);
    let wz = wz + 34.0 * fbm(x / 170.0 - 9.0, z / 170.0 + 31.0, 3, seed ^ 14);
    let p = Vec2::new(wx, wz);
    let mut e = SEA_BED;
    for b in &layout.bumps {
        e += bump_height(b, p);
    }
    let land = smoothstep(-4.0, 22.0, e);
    let high = e.max(0.0);
    e += (ridged(x / 420.0, z / 420.0, 5, seed ^ 21) - 0.5) * (14.0 + 0.42 * high) * land;
    e += fbm(x / 150.0, z / 150.0, 4, seed ^ 22) * 7.0 * land;
    // A gentle shelf at the shore: beaches you can drive onto, shallows beyond.
    if e < 9.0 {
        let t = smoothstep(-14.0, 9.0, e);
        e *= mix(0.55, 1.0, t * t);
    }
    e
}

/// The height of every cell of the world.
pub(super) fn raise(layout: &Layout, seed: u32) -> Vec<f32> {
    let mut base = vec![0.0f32; GW * GD];
    // Each row stands by itself, so they are shared out.
    let hands = std::thread::available_parallelism().map_or(4, |n| n.get()).min(16);
    let share = GD.div_ceil(hands) * GW;
    std::thread::scope(|all| {
        for (part, rows) in base.chunks_mut(share).enumerate() {
            all.spawn(move || {
                for (k, h) in rows.iter_mut().enumerate() {
                    let k = part * share + k;
                    let p = Vec2::new((k % GW) as f32, (k / GW) as f32) * CELL;
                    *h = raw_height(layout, seed, p.x, p.y);
                    *h = layout.craters.iter().fold(*h, |h, c| c.shape(p, h, seed));
                    *h = layout.vales.iter().fold(*h, |h, v| v.shape(p, h, seed));
                    *h = layout.clefts.iter().fold(*h, |h, c| c.shape(p, h, seed));
                    *h = layout.slabs.iter().fold(*h, |h, s| s.shape(p, h, seed));
                    *h = layout.slumps.iter().fold(*h, |h, s| s.shape(p, h, seed));
                    *h = layout.lakes.iter().fold(*h, |h, l| l.shape(p, h, seed));
                }
            });
        }
    });
    wash(&mut base, &soft(layout));
    base
}

/// How far a road may stand off the land on a bank or in a cutting, m.
const BANKED: f32 = 4.0;

/// Whoever laid a road went by the spurs and hollows that would carry it, so
/// where one stands far off the ground the hillside comes up or goes down to
/// it, over a width that leaves a slope and not a wall. A causeway through
/// the sea stays a causeway, and the rim of a lake stays where it holds water.
pub(super) fn meet(base: &mut [f32], road: &[Vec3], lakes: &[Lake]) {
    let off: Vec<f32> = road
        .iter()
        .map(|p| {
            let land = super::sample_grid(base, p.x, p.z);
            let gap = p.y - land;
            (gap.abs() - BANKED).max(0.0).copysign(gap) * smoothstep(1.0, 4.0, land)
        })
        .collect();
    // The hill does not follow every dip under the road, only the run of it.
    let run = |i: usize| {
        let near = &off[i.saturating_sub(8)..(i + 9).min(off.len())];
        near.iter().sum::<f32>() / near.len() as f32
    };
    // The nearest bit of road to each cell, and what it asks for there.
    let mut asked: BTreeMap<usize, (f32, f32)> = BTreeMap::new();
    for (i, p) in road.iter().enumerate() {
        let lift = run(i);
        if lift.abs() < 0.2 {
            continue;
        }
        let reach = 50.0 + 4.0 * lift.abs();
        let span = |v: f32, n: usize| (((v - reach) / CELL).max(0.0) as usize, (((v + reach) / CELL) as usize + 1).min(n - 1));
        let ((x0, x1), (z0, z1)) = (span(p.x, GW), span(p.z, GD));
        for iz in z0..=z1 {
            for ix in x0..=x1 {
                let d = p.xz().distance(Vec2::new(ix as f32, iz as f32) * CELL);
                let near = asked.entry(iz * GW + ix).or_insert((f32::MAX, 0.0));
                if d < near.0 {
                    *near = (d, lift * (1.0 - smoothstep(CELL, reach, d)));
                }
            }
        }
    }
    for (k, (_, lift)) in asked {
        // Nothing here makes land out of the sea or lets the sea in.
        if base[k] > 0.0 {
            let at = Vec2::new((k % GW) as f32, (k / GW) as f32) * CELL;
            let lift = lakes.iter().fold(lift, |lift, l| lift * smoothstep(l.reach(), l.reach() + BRIM * 0.5, at.distance(l.centre)));
            base[k] = (base[k] + lift * smoothstep(0.0, 6.0, base[k])).max(base[k].min(2.5));
        }
    }
}

/// How freely rain cuts into each cell: not at all where people have made
/// their ground, and as it likes a couple of hundred metres off.
fn soft(layout: &Layout) -> Vec<f32> {
    let mut soft = vec![1.0f32; GW * GD];
    let mut keep = |at: Vec2, near: f32, far: f32| {
        let span = |v: f32, n: usize| (((v - far) / CELL).max(0.0) as usize, (((v + far) / CELL) as usize + 1).min(n - 1));
        let ((x0, x1), (z0, z1)) = (span(at.x, GW), span(at.y, GD));
        for iz in z0..=z1 {
            for ix in x0..=x1 {
                let d = at.distance(Vec2::new(ix as f32, iz as f32) * CELL);
                let s = &mut soft[iz * GW + ix];
                *s = s.min(smoothstep(near, far, d));
            }
        }
    };
    for road in &layout.roads {
        for p in super::course(&road.through, 24.0) {
            keep(p, 40.0, 190.0);
        }
    }
    for &(at, r) in &layout.kept {
        keep(at, r, r + 160.0);
    }
    // A stream down a cleft would only make it a gully.
    for cleft in &layout.clefts {
        let line: Vec<(f32, f32)> = cleft.line.iter().map(|&(x, z, _)| (x, z)).collect();
        for p in super::course(&line, 24.0) {
            keep(p, 40.0, 110.0);
        }
    }
    for p in layout.slumps.iter().flat_map(|s| s.young()) {
        keep(p.into(), 70.0, 130.0);
    }
    // Nor may it cut a way out for the water in a lake.
    for lake in &layout.lakes {
        keep(lake.centre, lake.reach() + BRIM, lake.reach() + BRIM + 60.0);
    }
    for crater in &layout.craters {
        let out = crater.rim.iter().map(|r| r.2).fold(0.0, f32::max) + CREST * 2.0;
        keep(crater.centre, out, out + 90.0);
    }
    soft
}

/// How many times the rain comes, how hard it cuts, and the steepest a
/// slope of broken rock will stand.
const STORMS: usize = 14;
const CUT: f32 = 0.028;
const REPOSE: f32 = 1.05;

/// Rain runs down to the sea and takes the ground with it. The more water
/// comes by and the steeper it falls the more it cuts, so small gullies join
/// into valleys and what is left between them is ridges.
fn wash(base: &mut [f32], soft: &[f32]) {
    let uncut = base.to_vec();
    let mut through = vec![0.0f32; base.len()];
    let mut down = vec![(0usize, 1.0f32); base.len()];
    let mut order = Vec::new();
    for storm in 0..STORMS {
        // The ways down change slowly, so they are not asked for every time.
        if storm % 3 == 0 {
            let level;
            (level, order) = cover::flood(base);
            for &k in &order {
                // Never quite the steepest way, or it would run dead straight
                // along the cells down every even slope.
                let fall = |&(n, far): &(usize, f32)| (level[n] - level[k]) / far * (0.55 + 0.9 * rand01(n as i32, k as i32, storm as u32));
                down[k] = cover::beside(k).min_by(|a, b| fall(a).total_cmp(&fall(b))).unwrap();
                through[k] = 1.0;
            }
            for &k in order.iter().rev().filter(|&&k| base[k] > 0.0) {
                through[down[k].0] += through[k];
            }
        }
        // Up from the sea: each cell is let down towards the one below it.
        for &k in &order {
            let (to, far) = down[k];
            let below = base[to].max(0.0);
            if base[k] > below {
                let cut = CUT * soft[k] * through[k].sqrt() * CELL / far;
                base[k] = (base[k] + cut * below) / (1.0 + cut);
            }
        }
        // Then the banks that leaves slump.
        let before = base.to_vec();
        for &k in order.iter().filter(|&&k| before[k] > 0.0) {
            let slump: f32 = cover::beside(k)
                .map(|(n, far)| {
                    let fall = before[n].max(0.0) - before[k];
                    0.03 * fall + 0.09 * (fall.abs() - REPOSE * far).max(0.0).copysign(fall)
                })
                .sum();
            base[k] = before[k] + slump * soft[k];
        }
    }
    // A stream works from side to side. Share each cut out over its banks: a
    // gully one cell wide is more than the smooth ground between can follow.
    let mut cut: Vec<f32> = base.iter().zip(&uncut).map(|(now, was)| now - was).collect();
    for _ in 0..2 {
        let from = cut.clone();
        for &k in &order {
            let round = cover::beside(k).map(|(n, far)| from[n] * if far > CELL { 0.0625 } else { 0.125 });
            cut[k] = from[k] * 0.25 + round.sum::<f32>();
        }
    }
    for &k in &order {
        base[k] = uncut[k] + cut[k];
    }
}
