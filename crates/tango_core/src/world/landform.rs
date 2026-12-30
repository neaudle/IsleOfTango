// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The shape of the land before anybody lived on it. The plan in `island.rs`
//! says where the high ground, the long ridges, the sounds and the cliffs
//! are. Here that plan becomes a height for every cell, and then rain runs
//! down it for a long time and cuts the valleys nobody drew.
//!
//! Later forms go over earlier ones, in this order: domes and cones add up,
//! spines stand out of them, troughs are cut through both, and cliffs lift
//! whatever land is left at the edge of the sea. Lava flows cut the domes and
//! spines into steps where there are any, and a crater goes over the lot.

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

/// A long crest: a ridge, a headland or a bar of sand. It stands as high as
/// it says above the sea and falls to the sea bed at its reach either side.
pub struct Spine {
    /// Along the crest: x, height, z.
    pub crest: Vec<Vec3>,
    /// How far out its foot is at each of those points.
    pub reach: Vec<f32>,
}

/// A valley that ice has been down: a flat floor and walls that steepen. Where
/// the floor is below the sea it is a sound.
pub struct Trough {
    /// Down the middle: x, height of the floor, z.
    pub floor: Vec<Vec3>,
    /// Half the width of the floor.
    pub half: f32,
    /// How quickly the walls steepen: the height they gain in the first 100 m.
    pub wall: f32,
}

/// A stretch of coast that ends in a cliff and not a beach.
pub struct Cliff {
    pub centre: Vec2,
    pub reach: f32,
    pub height: f32,
}

/// What is left of a volcano that has blown its top off: a ring of crags
/// round a level floor, worn right through on one side.
pub struct Crater {
    pub centre: Vec2,
    /// How far out the floor goes, where the crest of the ring stands, and
    /// where the mountain is itself again.
    pub floor: f32,
    pub crest: f32,
    pub foot: f32,
    /// How high the floor lies, and how far the crags stand over it.
    pub level: f32,
    pub crags: f32,
    /// The way out of the gap, and how far either side of that it goes, radians.
    pub gap: Vec2,
    pub wide: f32,
}

impl Crater {
    fn shape(&self, p: Vec2, land: f32, seed: u32) -> f32 {
        let out = p - self.centre;
        let d = out.length();
        if d >= self.foot {
            return land;
        }
        // Crags and dips along the crest, and buttresses down inside it.
        let ragged = fbm(p.x / 70.0, p.y / 70.0, 4, seed ^ 41);
        let shut = smoothstep(self.wide * 0.35, self.wide, out.angle_to(self.gap).abs());
        let d = d + ragged * 26.0 * shut * smoothstep(self.floor, self.crest, d) * (1.0 - smoothstep(self.crest, self.foot, d));
        let crest = self.level + mix(5.0, self.crags * (1.0 + 0.9 * ragged), shut);
        if d < self.crest {
            let up = ((d - self.floor) / (self.crest - self.floor)).max(0.0);
            // A gentle shore, then steeper all the way to the top.
            return mix(self.level + 0.02 * d, crest, up.powf(1.6));
        }
        mix(crest, land, smoothstep(self.crest, self.foot, d))
    }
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
    /// Up from the sea: z, and how high the ground is there.
    pub up: Vec<(f32, f32)>,
}

/// How much of what was there before a hillside keeps, and the most that can come to, m.
const KEPT: f32 = 0.2;
const LUMP: f32 = 1.8;

impl Hillside {
    pub(super) fn shape(&self, p: Vec2, land: f32) -> f32 {
        let much = 1.0 - smoothstep(self.reach, self.foot, p.distance(self.centre));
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

/// Country made of old lava, one flow lying on another. Wherever the land
/// climbs it goes up in steps: a long green tread, then a scarp where the
/// edge of the next flow stands bare. The whole pile has been tipped, so
/// every tread is a ramp up one way and a drop the other.
pub struct Flows {
    pub centre: Vec2,
    /// It is all steps this far out from the middle, and none past `foot`.
    pub reach: f32,
    pub foot: f32,
    /// How thick a flow is, m.
    pub thick: f32,
    /// Which way they are tipped up, and how much, in metres per metre.
    pub dip: Vec2,
    /// Ground where people settled is left as it was: centre, radius.
    pub clear: Vec<(Vec2, f32)>,
}

/// How much of the climb over one flow is scarp, and how much of its height
/// is left to the tread.
const SCARP: f32 = 0.2;
const TREAD: f32 = 0.16;

impl Flows {
    /// How high the land is once it is stepped, and how much of it that is.
    fn shape(&self, p: Vec2, land: f32, seed: u32) -> (f32, f32) {
        let within = 1.0 -smoothstep(self.reach, self.foot, p.distance(self.centre));
        let clear = self.clear.iter().map(|&(c, r)| smoothstep(r, r + 130.0, p.distance(c))).fold(1.0, f32::min);
        // The shore keeps its beaches.
        let much = within * clear * smoothstep(5.0, 16.0, land);
        if much <= 0.0 {
            return (land, 0.0);
        }
        // No flow is quite as thick in one place as in another.
        let datum = self.dip.dot(p - self.centre) + 0.45 * self.thick * fbm(p.x / 380.0, p.y / 380.0, 3, seed ^ 51);
        let up = (land - datum) / self.thick;
        let (flow, part) = (up.floor(), up - up.floor());
        let step = TREAD * (part / (1.0 - SCARP)).min(1.0) + (1.0 - TREAD) * smoothstep(1.0 - SCARP, 1.0, part);
        // Where a tread would run out under the sea there was nothing to cut.
        let stepped = (datum + self.thick * (flow + step)).max(land.min(11.0));
        (mix(land, stepped, much), much)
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

/// How far a point is from each stretch of a line, which stretch it is, how far
/// along that the nearest spot is and how high the line is there.
fn beside(line: &[Vec3], p: Vec2) -> impl Iterator<Item = (f32, usize, f32, f32)> {
    line.windows(2).enumerate().map(move |(i, w)| {
        let (a, ab) = (w[0].xz(), w[1].xz() - w[0].xz());
        let t = ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
        (p.distance(a + ab * t), i, t, mix(w[0].y, w[1].y, t))
    })
}

/// The higher of two slopes, with the corner between them worn off.
fn over(a: f32, b: f32, round: f32) -> f32 {
    let h = (round - (a - b).abs()).max(0.0) / round;
    a.max(b) + h * h * round * 0.25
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
    // No ridge is the same width all the way: spurs and coves down its sides.
    let ragged = 1.0 + 0.5 * fbm(x / 240.0, z / 240.0, 3, seed ^ 24);
    for s in &layout.spines {
        let flank = |(d, i, t, crest): (f32, usize, f32, f32)| {
            let out = d * ragged / mix(s.reach[i], s.reach[i + 1], t);
            // Under the sea it is no ridge but a bank, flat on top.
            let up = if crest < 0.0 { (1.0 - out * out).max(0.0).powi(2) } else { (1.0 - out).max(0.0).powf(1.25) };
            mix(SEA_BED, crest, up)
        };
        let top = beside(&s.crest, p).map(flank).fold(SEA_BED, f32::max);
        if top > SEA_BED {
            e = over(e, top, 14.0);
        }
    }
    for t in &layout.troughs {
        let (d, _, _, floor) = beside(&t.floor, p).min_by(|a, b| a.0.total_cmp(&b.0)).expect("a trough has two ends");
        let up = (d - t.half).max(0.0) / 100.0;
        e = -over(-e, -(floor + t.wall * up * up), 14.0);
    }
    let land = smoothstep(-4.0, 22.0, e);
    // Lava lies flat: the steps are cut in the broad land, and there is less
    // of everything smaller on them.
    let mut even = 0.0f32;
    for f in &layout.flows {
        let (stepped, much) = f.shape(Vec2::new(x, z), e, seed);
        (e, even) = (stepped, even.max(much));
    }
    let high = e.max(0.0);
    let land = land * (1.0 - 0.8 * even);
    e += (ridged(x / 420.0, z / 420.0, 5, seed ^ 21) - 0.5) * (14.0 + 0.42 * high) * land;
    e += fbm(x / 150.0, z / 150.0, 4, seed ^ 22) * 7.0 * land;
    let edge = e;
    // A gentle shelf at the shore: beaches you can drive onto, shallows beyond.
    if e < 9.0 {
        let t = smoothstep(-14.0, 9.0, e);
        e *= mix(0.55, 1.0, t * t);
    }
    let cliff = layout.cliffs.iter().map(|c| c.height * (1.0 - smoothstep(0.6, 1.0, p.distance(c.centre) / c.reach))).fold(0.0, f32::max);
    if cliff > 0.0 && edge > 0.0 {
        let top = cliff * (1.0 + mix(0.5, 0.06, even) * fbm(x / 95.0, z / 95.0, 3, seed ^ 23));
        // (It takes a few cells to rise, or its edge would be a staircase.)
        e = e.max(top * smoothstep(0.0, 8.0, edge));
    }
    layout.craters.iter().fold(e, |e, c| c.shape(Vec2::new(x, z), e, seed))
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
                    *h = raw_height(layout, seed, (k % GW) as f32 * CELL, (k / GW) as f32 * CELL);
                }
            });
        }
    });
    for f in &layout.flows {
        weather(&mut base, f);
    }
    wash(&mut base, &soft(layout));
    base
}

/// Take the corners off the scarps. One that is only a cell wide would follow
/// the grid and not the hill.
fn weather(base: &mut [f32], flows: &Flows) {
    let from = base.to_vec();
    for (k, h) in base.iter_mut().enumerate().filter(|(k, _)| from[*k] > 0.0) {
        let at = Vec2::new((k % GW) as f32, (k / GW) as f32) * CELL;
        if at.distance(flows.centre) < flows.foot {
            *h = from[k] * 0.25 + cover::beside(k).map(|(n, far)| from[n].max(0.0) * if far > CELL { 0.0625 } else { 0.125 }).sum::<f32>();
        }
    }
}

/// How far a road may stand off the land on a bank or in a cutting, m.
const BANKED: f32 = 4.0;

/// Whoever laid a road went by the spurs and hollows that would carry it, so
/// where one stands far off the ground the hillside comes up or goes down to
/// it, over a width that leaves a slope and not a wall. A causeway through
/// the sea stays a causeway.
pub(super) fn meet(base: &mut [f32], road: &[Vec3]) {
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
    for burn in &layout.burns {
        for p in super::course(&burn.through, 24.0) {
            keep(p, 30.0, 110.0);
        }
    }
    for &(at, r) in layout.pads.iter().chain(&layout.kept) {
        keep(at, r, r + 160.0);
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
