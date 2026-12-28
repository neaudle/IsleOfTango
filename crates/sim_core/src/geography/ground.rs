//! One ground for the whole island, in metres.
//!
//! Regional relief is the natural land. A settlement is built on a flat
//! foundation at floor level around every room and street its people use, and
//! the relief takes over with a smooth rise over `BLEND` metres. The same
//! height answers for a doorstep, a regional trail and a summit, so nothing is
//! "inside a village" or "outside" one: there is only distance from where
//! people have levelled the ground.
use super::{regional_relief, rock_relief};
use crate::{Content, Portal, Waypoint};
use std::collections::BTreeMap;

/// Distance over which the relief rises from a foundation to its natural height.
pub const BLEND: f64 = 300.;
/// The same over the natural seabed: how far fill slopes out from made
/// ground before the bottom is its own depth again.
pub const SEA_BLEND: f64 = 75.;
/// Mean water plane used by the coast and its rendered shoreline.
pub const SEA_LEVEL: f64 = -3.2;
/// Beyond this distance from any foundation the ground is wholly natural.
pub const REACH: f64 = 600.;
const BUCKET: f64 = REACH;
/// The relief has detail finer than any map cell: average a few samples.
const SMOOTH: f64 = 70.;

pub const CROSSWIND_LANDING: &str = "crosswind-landing";
pub const CROSSWIND_DECK: f64 = 80.;
/// One berth per Reach boat along the deck's channel face, 8 m apart for
/// 5.2 m hulls, inside the stretch `crosswind_shore` proves wet.
pub const CROSSWIND_BERTH_OFFSETS: [f64; 6] = [37., 45., 53., 61., 69., 77.];
pub const CROSSWIND_BERTH_X: f64 = -5.;
pub const CROSSWIND_CHANNEL_X: f64 = -13.;

#[derive(PartialEq)]
struct Foundation {
    a: [f64; 2],
    b: [f64; 2],
    r: f64,
}

#[derive(PartialEq)]
pub struct Ground {
    seed: u64,
    grid: BTreeMap<(i64, i64), Vec<Foundation>>,
    cape: Vec<(Waypoint, Waypoint, f64)>,
    strands: Vec<Strand>,
}

/// Fall of a strand's sand toward the sea, metres in a metre.
pub const STRAND_FALL: f64 = 0.12;
/// How far below the floor datum a strand's made slope runs before the
/// natural seabed takes over: under the lowest spring tide.
const STRAND_FOOT: f64 = 4.4;

/// A settlement's strand: sand that falls from the back of the beach, where
/// its people come down to it, out under the lowest tide. The landward half
/// is the levelled ground it always was; from the middle outward it shelves,
/// so the tide has somewhere to come and go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strand {
    /// Room index of the strand.
    pub room: usize,
    pub centre: [f64; 2],
    /// Unit vector out to sea.
    pub seaward: [f64; 2],
    /// Half the breadth of the sand along the shore.
    pub half: f64,
}

impl Strand {
    /// Metres out to sea from the middle of the strand, and along it.
    pub fn local(&self, x: f64, y: f64) -> (f64, f64) {
        let (dx, dy) = (x - self.centre[0], y - self.centre[1]);
        (
            dx * self.seaward[0] + dy * self.seaward[1],
            -dx * self.seaward[1] + dy * self.seaward[0],
        )
    }
    /// The point `out` metres to sea and `along` metres down the shore.
    pub fn point(&self, out: f64, along: f64) -> [f64; 2] {
        [
            self.centre[0] + out * self.seaward[0] - along * self.seaward[1],
            self.centre[1] + out * self.seaward[1] + along * self.seaward[0],
        ]
    }
    /// Height of the made sand `out` metres to sea.
    pub fn shelf(out: f64) -> f64 {
        (-STRAND_FALL * out.max(0.)).max(-STRAND_FOOT)
    }
    /// How far out the sand stands at `height`.
    pub fn out_at(height: f64) -> f64 {
        (-height / STRAND_FALL).clamp(0., STRAND_FOOT / STRAND_FALL)
    }
    /// Metres from the made sand, 0 on it.
    fn gap(&self, x: f64, y: f64) -> f64 {
        let (out, along) = self.local(x, y);
        let reach = STRAND_FOOT / STRAND_FALL;
        ((out - out.clamp(0., reach)).hypot(along) - self.half).max(0.)
    }
}

fn cell(x: f64, y: f64) -> (i64, i64) {
    ((x / BUCKET).floor() as i64, (y / BUCKET).floor() as i64)
}

/// Natural relief averaged over a small neighbourhood.
pub(super) fn natural(seed: u64, x: f64, y: f64) -> f64 {
    let mut sum = 0.;
    for u in [-1., 0., 1.] {
        for v in [-1., 0., 1.] {
            sum += regional_relief(seed, x + u * SMOOTH, y + v * SMOOTH);
        }
    }
    rock_relief(seed, x, y, sum / 9.)
}

impl Ground {
    pub fn new(seed: u64, d: &Content) -> Self {
        Self::build(seed, d, false)
    }

    /// The road survey predates the extra houses and their access streets.
    /// Use the same foundations when rebuilding it from a populated save.
    pub(crate) fn survey(seed: u64, d: &Content) -> Self {
        Self::build(seed, d, true)
    }

    fn build(seed: u64, d: &Content, survey: bool) -> Self {
        let mut grid: BTreeMap<(i64, i64), Vec<Foundation>> = BTreeMap::new();
        let mut put = |f: Foundation| {
            let (cx, cy) = cell((f.a[0] + f.b[0]) / 2., (f.a[1] + f.b[1]) / 2.);
            grid.entry((cx, cy)).or_default().push(f);
        };
        let approach = d.rooms.iter().find(|r| r.key == "light-headland");
        // A far place on the wild ground has no foundation, but a station's
        // centre does: it is where its people live.
        let centres: Vec<_> = (0..d.settlements.len()).map(|k| d.center(k)).collect();
        for r in d
            .rooms
            .iter()
            .enumerate()
            .filter(|(i, r)| {
                (!survey || !r.key.contains("-home-"))
                    && (approach.is_none() || r.key != "light-tower")
                    && (!matches!(r.portal, Portal::Trail | Portal::Sea) || centres.contains(i))
            })
            .map(|(_, r)| r)
        {
            put(Foundation {
                a: [r.x, r.y],
                b: [r.x, r.y],
                r: r.width.hypot(r.depth) / 2. + 6.,
            });
        }
        // A strand room with the sea beside it shelves into the water.
        let mut strands = Vec::new();
        for t in &d.settlements {
            let Some(room) = t
                .shore
                .as_ref()
                .and_then(|key| d.rooms.iter().position(|r| &r.key == key))
            else {
                continue;
            };
            let r = &d.rooms[room];
            let mut sea = [0., 0.];
            let mut wet = 0;
            for k in 0..24 {
                let a = std::f64::consts::TAU * f64::from(k) / 24.;
                let (ux, uy) = (a.cos(), a.sin());
                for ring in [60., 100., 140.] {
                    if natural(seed, r.x + ux * ring, r.y + uy * ring) < SEA_LEVEL + 0.2 {
                        sea[0] += ux;
                        sea[1] += uy;
                        wet += 1;
                    }
                }
            }
            // Water on every side: the sand runs on the way people came.
            if wet >= 36 && sea[0].hypot(sea[1]) < wet as f64 * 0.25 {
                let from = &d.rooms[r.parent];
                sea = [r.x - from.x, r.y - from.y];
            }
            let l = sea[0].hypot(sea[1]);
            if l < 1.5 {
                continue;
            }
            strands.push(Strand {
                room,
                centre: [r.x, r.y],
                seaward: [sea[0] / l, sea[1] / l],
                half: r.width.hypot(r.depth) / 2. + 6.,
            });
        }
        for s in d.streets().iter().filter(|s| !survey && !s.trail) {
            put(Foundation {
                a: [s.a[0], s.a[1]],
                b: [s.b[0], s.b[1]],
                r: 8.,
            });
        }
        // Grade the service walk to its surveyed levels. The larger pad
        // supports both the keeper's room and the beacon behind it.
        let mut cape = Vec::new();
        if let Some(approach) = approach
            && let Some(tower) = d.rooms.iter().find(|r| r.key == "light-tower")
        {
            let pad = [tower.x + 8., tower.y, tower.z];
            cape.push((pad, pad, 38.));
            cape.extend(approach.trail.windows(2).map(|w| (w[0], w[1], 5.)));
        }
        // The strand is its own made ground: a levelled pad there would
        // stand as a bar of fill in the water beside the sand.
        for s in &strands {
            for pads in grid.values_mut() {
                pads.retain(|f| f.a != s.centre || f.b != s.centre);
            }
        }
        Self { seed, grid, cape, strands }
    }

    /// Metres from the nearest levelled ground, 0 on it, capped at `REACH`.
    pub fn gap(&self, x: f64, y: f64) -> f64 {
        self.flat_gap(x, y).min(self.cape_grade(x, y).0)
    }

    fn cape_grade(&self, x: f64, y: f64) -> (f64, f64) {
        let mut best = (REACH, 0.);
        for &(a, b, radius) in &self.cape {
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let t =
                (((x - a[0]) * dx + (y - a[1]) * dy) / (dx * dx + dy * dy).max(1e-9)).clamp(0., 1.);
            let gap = ((x - a[0] - t * dx).hypot(y - a[1] - t * dy) - radius).max(0.);
            if gap < best.0 {
                best = (gap, a[2] + t * (b[2] - a[2]));
            }
        }
        best
    }

    fn flat_gap(&self, x: f64, y: f64) -> f64 {
        let (cx, cy) = cell(x, y);
        let mut best = REACH;
        // Try the local cell first. Tyres usually sit directly on a road
        // foundation, so zero settles the minimum without visiting the town.
        for i in [cx, cx - 1, cx + 1] {
            for j in [cy, cy - 1, cy + 1] {
                for f in self.grid.get(&(i, j)).into_iter().flatten() {
                    let v = [f.b[0] - f.a[0], f.b[1] - f.a[1]];
                    let l = (v[0] * v[0] + v[1] * v[1]).max(1e-9);
                    let t = (((x - f.a[0]) * v[0] + (y - f.a[1]) * v[1]) / l).clamp(0., 1.);
                    let dx = x - f.a[0] - v[0] * t;
                    let dy = y - f.a[1] - v[1] * t;
                    // Each component alone bounds the distance from below.
                    if dx.abs().max(dy.abs()) - f.r >= best {
                        continue;
                    }
                    best = best.min(dx.hypot(dy) - f.r);
                    if best <= 0. {
                        return 0.;
                    }
                }
            }
        }
        best
    }

    /// Find a continuous wet deck and enough depth along its sheltered face
    /// for every berthed boat to reach open water at spring low tide.
    pub fn crosswind_shore(&self, x: f64, apron: f64) -> Option<f64> {
        (0..=160).map(|i| apron + f64::from(i) * 4.).find(|&shore| {
            let wet = |dx, dz| self.height(x + dx, shore + dz) < SEA_LEVEL - 1.;
            (0..=40).all(|i| {
                [-3., 0., 3.]
                    .into_iter()
                    .all(|dx| wet(dx, f64::from(i) * 2.))
            }) && (18..=50).all(|i| {
                [CROSSWIND_CHANNEL_X - 2., CROSSWIND_BERTH_X, -3.]
                    .into_iter()
                    .all(|dx| wet(dx, f64::from(i) * 2.))
            })
        })
    }

    pub fn natural(&self, x: f64, y: f64) -> f64 {
        natural(self.seed, x, y)
    }

    /// The strands that shelve into the sea.
    pub fn strands(&self) -> &[Strand] {
        &self.strands
    }
    pub fn strand(&self, room: usize) -> Option<&Strand> {
        self.strands.iter().find(|s| s.room == room)
    }

    /// Ground height in metres; negative is below the floor datum, and the
    /// sea stands at `SEA_LEVEL`.
    pub fn height(&self, x: f64, y: f64) -> f64 {
        let h = self.built(x, y);
        // A strand's sand overrules whatever was levelled across it and eases
        // back into the land and the seabed on either side.
        let mut best: Option<(f64, f64)> = None;
        for s in &self.strands {
            let gap = s.gap(x, y);
            if gap < SEA_BLEND && best.is_none_or(|(g, _)| gap < g) {
                best = Some((gap, Strand::shelf(s.local(x, y).0)));
            }
        }
        match best {
            Some((gap, shelf)) if gap <= 0. => shelf,
            // Ground standing above the sand is cut back to it over a long
            // run; deeper water beside it comes back quickly, so the sand
            // raises no bar across the bay.
            Some((gap, shelf)) => {
                let w = 1. - super::smooth(gap / if h < shelf { 25. } else { SEA_BLEND });
                h + (shelf - h) * w
            }
            None => h,
        }
    }

    fn built(&self, x: f64, y: f64) -> f64 {
        let (cape_gap, grade) = self.cape_grade(x, y);
        if cape_gap == 0. {
            return grade;
        }
        let gap = self.flat_gap(x, y);
        if gap == 0. {
            return 0.;
        }
        let natural = self.natural(x, y);
        // Made ground runs out into the sea only a little way: the water
        // comes back close under a waterfront, where a hillside is cut
        // back gently for a long way behind a town.
        let h = natural * super::smooth(gap / if natural < 0. { SEA_BLEND } else { BLEND });
        if cape_gap >= 70. {
            return h;
        }
        let blend = super::smooth(cape_gap / 70.);
        grade + (h - grade) * blend
    }
}
