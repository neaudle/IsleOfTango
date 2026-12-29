// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The ground of a hot spring: a runnel that comes out of the rocks, goes
//! through a gap between two boulders and fills a pool, and what runs off
//! the pool down the hill. All of it is cut into the island like a burn is.
//!
//! How much of the runnel has water in it and how warm the pool stands
//! belong to `crate::spring`, which says so here for wheels, feet and eyes.

use crate::noise::{mix, smoothstep};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::sync::atomic::{AtomicU32, Ordering};

/// Where one is to be, before it is dug.
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    pub vent: Vec2,
    /// The middle of the gap in the rocks.
    pub gap: Vec2,
    pub pool: Vec2,
    /// Where what runs off the pool sinks back into the hill.
    pub sink: Vec2,
}

/// About how far the edge of the pool is from its middle, and how deep it is, m.
pub const POOL: f32 = 3.7;
pub const DEPTH: f32 = 0.86;
/// How deep the runnel runs, m: a wheel goes through it without noticing.
pub const RUNS: f32 = 0.07;
/// Half the width of its bed, and how far its banks run out, m.
pub const BED: f32 = 0.42;
const BANK: f32 = 0.75;
/// How far out from its bed it has whitened the ground, m.
const SPLASH: f32 = 1.5;
/// How far below the ground beside it the bed is cut, m.
const CUT: f32 = 0.2;
/// Half the width of the gap between the two boulders, and half its length, m.
pub const GAP: Vec2 = Vec2::new(0.47, 1.15);
/// The furthest any of it shapes the ground from the middle of the pool, m.
const REACH: f32 = 48.0;

#[derive(Debug, Default)]
struct Water {
    /// How far down the runnel the water starts below the gap, how far it
    /// has got, both in metres from the vent, and how warm the pool is, 0..1.
    tail: AtomicU32,
    front: AtomicU32,
    warmth: AtomicU32,
}

#[derive(Debug)]
pub struct Spring {
    pub plan: Plan,
    /// How high the pool stands.
    pub level: f32,
    /// Down the middle of the bed, about half a metre apart: x, bed height,
    /// z. First from the vent to the pool, then from the pool away.
    pub runnel: Vec<Vec3>,
    pub runoff: Vec<Vec3>,
    water: Water,
}

/// A point against a runnel: how far off its middle, how far down it, how
/// high the bed is there and which way it goes.
struct Near {
    d: f32,
    along: f32,
    bed: f32,
    dir: Vec2,
}

fn near(pts: &[Vec3], p: Vec2) -> Option<Near> {
    let mut best: Option<Near> = None;
    let mut along = 0.0;
    for pair in pts.windows(2) {
        let (a, b) = (pair[0].xz(), pair[1].xz());
        let (ab, len) = (b - a, a.distance(b));
        let t = ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
        let d = p.distance(a + ab * t);
        if d < BED + SPLASH && best.as_ref().is_none_or(|n| d < n.d) {
            best = Some(Near { d, along: along + t * len, bed: mix(pair[0].y, pair[1].y, t), dir: ab / len });
        }
        along += len;
    }
    best
}

/// The length of a runnel, m.
pub fn length(pts: &[Vec3]) -> f32 {
    pts.windows(2).map(|w| w[0].xz().distance(w[1].xz())).sum()
}

impl Spring {
    /// Dig it into the ground as it lies. `height` is the ground before.
    pub(super) fn dig(plan: Plan, height: impl Fn(Vec2) -> f32) -> Spring {
        let rim = (0..24).map(|k| {
            let a = k as f32 / 24.0 * std::f32::consts::TAU;
            height(plan.pool + Vec2::from_angle(a) * (edge(a) + 0.7))
        });
        let level = rim.fold(f32::MAX, f32::min) - 0.12;
        let lay = |through: &[Vec2], from: f32, to: Option<f32>| {
            let mut pts = Vec::new();
            for pair in through.windows(2) {
                let n = (pair[0].distance(pair[1]) / 0.5).ceil() as usize;
                pts.extend((0..n).map(|k| pair[0].lerp(pair[1], k as f32 / n as f32)));
            }
            pts.extend(through.last());
            let mut bed = from;
            pts.iter()
                .map(|p| {
                    let across = [-0.8, 0.0, 0.8].map(|s| height(*p + Vec2::X * s)).into_iter().fold(f32::MAX, f32::min);
                    bed = bed.min(across - CUT) - 0.002;
                    Vec3::new(p.x, to.map_or(bed, |low| bed.max(low)), p.y)
                })
                .collect::<Vec<_>>()
        };
        let into = plan.pool + (plan.gap - plan.pool).normalize() * (POOL - 0.5);
        let out = plan.pool + (plan.sink - plan.pool).normalize() * (POOL - 0.5);
        let bend = plan.pool.lerp(plan.sink, 0.55) + (plan.sink - plan.pool).perp().normalize() * 1.1;
        let runnel = lay(&[plan.vent, plan.gap, into], f32::MAX, Some(level - 0.03));
        let runoff = lay(&[out, bend, plan.sink], level - RUNS, None);
        Spring { plan, level, runnel, runoff, water: Water::default() }
    }

    /// The same ground, with water of its own in it.
    pub(super) fn apart(&self) -> Spring {
        let water = Water::default();
        for (to, from) in [(&water.tail, &self.water.tail), (&water.front, &self.water.front), (&water.warmth, &self.water.warmth)] {
            to.store(from.load(Ordering::Relaxed), Ordering::Relaxed);
        }
        Spring { plan: self.plan, level: self.level, runnel: self.runnel.clone(), runoff: self.runoff.clone(), water }
    }

    /// Between which two points down the runnel there is water below the gap.
    pub fn wet(&self) -> (f32, f32) {
        let read = |v: &AtomicU32| f32::from_bits(v.load(Ordering::Relaxed));
        (read(&self.water.tail), read(&self.water.front))
    }

    pub fn warmth(&self) -> f32 {
        f32::from_bits(self.water.warmth.load(Ordering::Relaxed))
    }

    /// Warm enough for anybody to want to be in it.
    pub fn warm(&self) -> bool {
        self.warmth() > 0.55
    }

    /// Whoever keeps the spring says how it stands.
    pub fn set(&self, wet: (f32, f32), warmth: f32) {
        for (to, v) in [(&self.water.tail, wet.0), (&self.water.front, wet.1), (&self.water.warmth, warmth)] {
            to.store(v.to_bits(), Ordering::Relaxed);
        }
    }

    /// How far down the runnel the middle of the gap is.
    pub fn gap_at(&self) -> f32 {
        self.plan.vent.distance(self.plan.gap)
    }

    /// The way the water goes through the gap.
    pub fn down(&self) -> Vec2 {
        (self.plan.gap - self.plan.vent).normalize()
    }

    /// The height of the bed in the gap.
    pub fn gap_bed(&self) -> f32 {
        near(&self.runnel, self.plan.gap).map_or(self.level, |n| n.bed)
    }

    fn off_pool(&self, p: Vec2) -> f32 {
        let d = p - self.plan.pool;
        d.length() / edge(d.y.atan2(d.x))
    }

    /// Whether this is over the pool.
    pub fn pooled(&self, p: Vec2) -> bool {
        self.off_pool(p) < 0.99
    }

    /// The ground here once it is dug, and how much of it is bare stone
    /// that the water has laid down, 0..1.
    pub(super) fn dug(&self, p: Vec2, h: f32) -> (f32, f32) {
        if p.distance_squared(self.plan.pool) > REACH * REACH {
            return (h, 0.0);
        }
        let (mut out, mut stone, mut cut) = (h, 0.0f32, false);
        for run in [&self.runnel, &self.runoff] {
            if let Some(n) = near(run, p) {
                let side = smoothstep(BED * 0.7, BED + BANK, n.d);
                out = out.min(mix(n.bed, h.max(n.bed), side));
                cut |= side < 1.0;
                stone = stone.max(1.0 - smoothstep(BED * 0.7, BED + SPLASH, n.d));
            }
        }
        let f = self.off_pool(p);
        if f < 1.6 {
            let lip = self.level + 0.07;
            let basin = if f < 1.0 { mix(self.level - DEPTH, lip, smoothstep(0.7, 1.0, f)) } else { mix(lip, h, smoothstep(1.0, 1.6, f)) };
            // Where the runnels cross the lip they go through it.
            out = if cut && f >= 0.8 { basin.min(out) } else { basin };
            stone = stone.max(1.0 - smoothstep(1.05, 1.5, f));
        }
        (out, stone)
    }

    /// How high water stands over ground this high, and which way it goes.
    pub(super) fn water(&self, p: Vec2, height: f32) -> Option<(f32, Vec2)> {
        if p.distance_squared(self.plan.pool) > REACH * REACH {
            return None;
        }
        if self.pooled(p) && height < self.level {
            return Some((self.level, Vec2::ZERO));
        }
        let (tail, front) = self.wet();
        let gap = self.gap_at();
        let above = |n: &Near| n.along < gap - GAP.y * 0.4 || n.along > tail && n.along < front;
        let within = |n: &Near| n.d < BED + BANK;
        let run = near(&self.runnel, p).filter(within).filter(above).or_else(|| near(&self.runoff, p).filter(within).filter(|_| self.warmth() > 0.3))?;
        let top = run.bed + RUNS;
        (height < top).then_some((top, run.dir * 0.9))
    }
}

/// How far the edge of the pool is from its middle, looking this way.
pub fn edge(a: f32) -> f32 {
    POOL * (1.0 + 0.09 * (2.0 * a + 0.8).sin() + 0.05 * (3.0 * a).sin())
}
