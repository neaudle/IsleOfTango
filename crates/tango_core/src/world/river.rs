// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Running water. A river is a line down the land with a level, a width and
//! a depth at each point of it. It cuts its own channel, a finer thing than
//! the grid the land is kept on, and whatever is in it is carried along. Rain
//! on the mountain makes it rise, all along alike (`spate`).

use super::near::Lines;
use super::{CELL, GW, Lake};
use crate::noise::{mix, smoothstep};
use crate::weather::Weather;
use glam::{Vec2, Vec3, Vec3Swizzles};

/// One point of a river as it is planned: where, how high the water stands,
/// half how wide it is and how deep in the middle, m.
#[derive(Clone, Copy, Debug)]
pub struct Bend {
    pub at: Vec2,
    pub level: f32,
    pub half: f32,
    pub deep: f32,
}

/// The same every couple of metres, with how fast it runs.
#[derive(Clone, Copy, Debug)]
pub struct Reach {
    /// x, the height of the water, z.
    pub at: Vec3,
    pub half: f32,
    pub deep: f32,
    /// Speed in the middle of it, m/s.
    pub speed: f32,
    /// How steeply it comes down here, rise over run.
    pub fall: f32,
}

#[derive(Default)]
pub struct River {
    pub reaches: Vec<Reach>,
    /// Which way each of them faces, along the line that halves its corner.
    pub across: Vec<Vec2>,
    lines: Lines,
}

/// The river beside one spot.
#[derive(Clone, Copy, Debug)]
pub struct Beside {
    /// How high it stands without any rain, m.
    pub level: f32,
    /// How far out from the middle the spot is, and half how wide it is there.
    pub off: f32,
    pub half: f32,
    pub deep: f32,
    /// Which way the middle of it runs, m/s.
    pub flow: Vec2,
}

/// How far apart the reaches are, m.
const EVERY: f32 = 2.0;
/// How far past its edge a river can still have cut the bank, m.
const BANK: f32 = 12.0;
/// How far past its edge water is ever the river's: further than a spate gets.
pub const SPILLS: f32 = 2.6;
/// The most it rises, m. In a spate the ford is over the belly of a rover on road springs.
pub const SPATE: f32 = 0.16;

impl River {
    pub fn new(bends: &[Bend]) -> River {
        if bends.len() < 2 {
            return River::default();
        }
        let line: Vec<(f32, f32)> = bends.iter().map(|b| (b.at.x, b.at.y)).collect();
        let course = super::course(&line, EVERY);
        // Where each planned point came out on the course. Between two of
        // them everything goes by distance.
        let mut marks: Vec<usize> = Vec::new();
        for b in bends {
            let from = marks.last().copied().unwrap_or(0);
            let near = (from..course.len()).min_by(|&i, &k| course[i].distance_squared(b.at).total_cmp(&course[k].distance_squared(b.at)));
            marks.push(near.unwrap());
        }
        let mut reaches: Vec<Reach> = Vec::new();
        for (i, p) in course.iter().enumerate() {
            let k = marks[1..].partition_point(|&m| m <= i).min(bends.len() - 2);
            let (a, b) = (bends[k], bends[k + 1]);
            let t = ((i - marks[k]) as f32 / (marks[k + 1] - marks[k]).max(1) as f32).clamp(0.0, 1.0);
            reaches.push(Reach { at: Vec3::new(p.x, mix(a.level, b.level, t), p.y), half: mix(a.half, b.half, t), deep: mix(a.deep, b.deep, t), speed: 0.0, fall: 0.0 });
        }
        let n = reaches.len();
        for i in 0..n {
            let (a, b) = (reaches[i.saturating_sub(2)].at, reaches[(i + 2).min(n - 1)].at);
            let r = &mut reaches[i];
            r.fall = (a.y - b.y) / a.xz().distance(b.xz()).max(0.1);
            // The same water goes faster where it is steep or squeezed.
            r.speed = ((0.5 + 5.5 * r.fall.max(0.0).sqrt()) * (2.4 / r.half).powf(0.7)).clamp(0.12, 5.0);
        }
        let pts: Vec<Vec3> = reaches.iter().map(|r| r.at).collect();
        let mut lines = Lines::default();
        let widest = reaches.iter().map(|r| r.half).fold(0.0, f32::max);
        lines.lay(0, &pts, widest + BANK, 0.0);
        River { across: super::Road::facing(&pts), reaches, lines }
    }

    pub fn beside(&self, p: Vec2) -> Option<Beside> {
        let near = |s: usize| {
            let (a, b) = (self.reaches[s].at.xz(), self.reaches[s + 1].at.xz());
            let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
            p.distance_squared(a + (b - a) * t)
        };
        let (s, d) = self.lines.at(p).iter().map(|l| (l.1 as usize, near(l.1 as usize))).min_by(|a, b| a.1.total_cmp(&b.1))?;
        let (a, b) = (&self.reaches[s], &self.reaches[s + 1]);
        // As a road's height is measured, so that no bend has a stair in it.
        let from = (p - a.at.xz()).dot(self.across[s]).max(0.0);
        let left = (b.at.xz() - p).dot(self.across[s + 1]).max(0.0);
        let t = if from + left > 1e-4 { from / (from + left) } else { 0.5 };
        let (off, half) = (d.sqrt(), mix(a.half, b.half, t));
        (off < half + BANK).then(|| Beside {
            level: mix(a.at.y, b.at.y, t),
            off,
            half,
            deep: mix(a.deep, b.deep, t),
            flow: (b.at.xz() - a.at.xz()).normalize_or_zero() * mix(a.speed, b.speed, t),
        })
    }

    /// The land to either side comes down, or up, to meet it.
    fn valley(&self, p: Vec2, land: f32) -> f32 {
        const WIDE: f32 = 34.0;
        let near = self.reaches.iter().map(|r| (p.distance(r.at.xz()) - r.half, r)).min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((d, r)) = near.filter(|n| n.0 < WIDE) else { return land };
        mix(r.at.y + 0.7 + 0.07 * d.max(0.0), land, smoothstep(5.0, WIDE, d))
    }

    /// Bring all the land beside it to where the river is, but for the rim
    /// of any lake.
    pub(super) fn settle(&self, base: &mut [f32], lakes: &[Lake]) {
        let pts = || self.reaches.iter().map(|r| r.at.xz());
        if self.reaches.is_empty() {
            return;
        }
        let (from, to) = ((pts().fold(Vec2::MAX, Vec2::min) - 60.0) / CELL, (pts().fold(Vec2::MIN, Vec2::max) + 60.0) / CELL);
        for iz in from.y as usize..=to.y as usize {
            for ix in from.x as usize..=to.x as usize {
                let h = &mut base[iz * GW + ix];
                let p = Vec2::new(ix as f32, iz as f32) * CELL;
                let clear = lakes.iter().map(|l| smoothstep(1.0, 9.0, p.distance(l.centre) - l.reach())).fold(1.0, f32::min);
                *h = mix(*h, self.valley(p, *h), clear);
            }
        }
    }
}

impl Beside {
    /// The channel it has cut: how high its bed or its bank is here.
    fn cut(&self) -> f32 {
        let past = self.off - self.half;
        if past < 0.0 {
            let u = self.off / self.half;
            // A pool shelves where a channel has sides.
            let side = mix(u.powi(4), u * u, smoothstep(4.0, 7.0, self.half));
            return self.level - self.deep * (1.0 - side);
        }
        // Easy enough to drive out over at first and then a wall, but for
        // where it is shallow: whoever crosses there has to get out again.
        let steep = mix(0.002, 0.012, smoothstep(0.13, 0.35, self.deep));
        self.level + 0.14 * past + steep * past.powi(3)
    }

    /// The land here once the river has been through it: never above the
    /// channel, nor so low beside it that the water would get out.
    pub(super) fn shape(&self, land: f32) -> f32 {
        let cut = self.cut();
        // No more than holds a spate in, or a track down to it gets a hump.
        let holds = cut.min(self.level + SPATE + 0.2);
        let bank = mix(holds, land, smoothstep(SPILLS, BANK, self.off - self.half));
        land.min(cut).max(bank.min(cut))
    }

    /// Whether water standing here would be the river's.
    pub fn wets(&self) -> bool {
        self.off < self.half + SPILLS
    }

    /// Which way the water goes at this spot and how fast, m/s: slower along the edges.
    pub fn current(&self) -> Vec2 {
        self.flow * (1.0 - 0.75 * smoothstep(0.35, 1.0, self.off / self.half))
    }
}

/// How far a river stands above its ordinary level, m. It is up within an
/// hour of heavy rain on the hill it comes from, and hours going down.
pub fn spate(weather: &Weather, clock: f64, hill: Vec2) -> f32 {
    if let Some(sky) = weather.forced {
        return SPATE * smoothstep(0.1, 0.7, sky.rain);
    }
    let (mut sum, mut all) = (0.0, 0.0);
    for k in 0..18 {
        let share = 0.86f32.powi(k);
        sum += share * weather.rain(clock - (k as f64 + 0.5) * 1800.0, hill);
        all += share;
    }
    SPATE * smoothstep(0.02, 0.38, sum / all)
}
