//! Regional surface drainage. Surveyed sites remain in their authored positions.
use super::{ground, relief, smooth};
use crate::{Landmark, Resource, draw};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet, BinaryHeap},
};

const W: usize = 211;
const H: usize = 121;
const STEP: f64 = 200.;

fn point(i: usize) -> (f64, f64) {
    (
        (i % W) as f64 * STEP - 11000.,
        (i / W) as f64 * STEP - 13000.,
    )
}

fn neighbors(i: usize, w: usize, h: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % w, i / w);
    (y.saturating_sub(1)..=(y + 1).min(h - 1))
        .flat_map(move |row| {
            (x.saturating_sub(1)..=(x + 1).min(w - 1)).map(move |col| row * w + col)
        })
        .filter(move |&j| j != i)
}

type Point = (f64, f64);

fn node(i: usize) -> Point {
    let (x, y) = point(i);
    // Keep the surveyed Reach burn profile and its road crossing aligned.
    if (-3400. ..=1000.).contains(&x) && (-5600. ..=400.).contains(&y) {
        return (x, y);
    }
    let offset = |axis| (draw(0, axis, i as u64) % 101) as f64 - 50.;
    (x + offset(8917), y + offset(8918))
}

fn elevation(seed: u64, p: Point) -> i32 {
    (relief(seed, p.0, p.1) * 100.).round() as i32
}

struct Flood {
    level: Vec<i32>,
    downstream: Vec<usize>,
    order: Vec<usize>,
}

impl Flood {
    fn solve(
        ground: &[i32],
        outlets: impl Iterator<Item = usize>,
        adjacent: impl Fn(usize) -> Vec<(usize, i32)>,
    ) -> Self {
        let mut level = vec![i32::MAX; ground.len()];
        let mut downstream = vec![usize::MAX; ground.len()];
        let mut queue = BinaryHeap::new();
        for i in outlets {
            level[i] = ground[i];
            downstream[i] = i;
            queue.push(Reverse((level[i], i)));
        }
        let mut order = Vec::with_capacity(ground.len());
        // The maximum elevation along a path includes the saddle between
        // samples. Relax an edge until its cheapest route to an outlet settles.
        while let Some(Reverse((z, i))) = queue.pop() {
            if z != level[i] {
                continue;
            }
            order.push(i);
            for (j, saddle) in adjacent(i) {
                let spill = z.max(saddle).max(ground[j]);
                if spill < level[j] {
                    level[j] = spill;
                    downstream[j] = i;
                    queue.push(Reverse((spill, j)));
                }
            }
        }
        Self {
            level,
            downstream,
            order,
        }
    }
}

/// One connected depression, with a single spill height and a footprint
/// sampled at terrain-mesh resolution. Cells index wet vertices, not discs.
pub struct Pool {
    pub level: f64,
    pub centre: Point,
    origin: Point,
    width: usize,
    wet: Vec<usize>,
}

impl Pool {
    pub const STEP: f64 = 40.;

    pub fn wet_vertices(&self) -> impl Iterator<Item = Point> + '_ {
        self.wet.iter().map(|&i| {
            (
                self.origin.0 + (i % self.width) as f64 * Self::STEP,
                self.origin.1 + (i / self.width) as f64 * Self::STEP,
            )
        })
    }

    pub fn has_vertex(&self, x: f64, y: f64) -> bool {
        let col = ((x - self.origin.0) / Self::STEP).round();
        let row = ((y - self.origin.1) / Self::STEP).round();
        col >= 0.
            && col < self.width as f64
            && row >= 0.
            && self
                .wet
                .binary_search(&(row as usize * self.width + col as usize))
                .is_ok()
    }
}

/// Flooded samples with a common spill and a connected water surface.
fn depressions(
    flood: &Flood,
    ground: &[i32],
    adjacent: impl Fn(usize) -> Vec<(usize, i32)>,
) -> Vec<Vec<usize>> {
    let mut visited = vec![false; ground.len()];
    let mut basins = vec![];
    for i in 0..ground.len() {
        let level = flood.level[i];
        if visited[i] || level <= ground[i] || level < 300 {
            continue;
        }
        visited[i] = true;
        let mut wet = vec![i];
        let mut head = 0;
        while let Some(&j) = wet.get(head) {
            for (k, saddle) in adjacent(j) {
                if !visited[k] && ground[k] < level && saddle < level && flood.level[k] == level {
                    wet.push(k);
                    visited[k] = true;
                }
            }
            head += 1;
        }
        basins.push(wet);
    }
    basins
}

// A town cuts into the natural relief. Its levelled streets drain at
// foundation height, even where the old basin rim was far higher. Reserve
// a whole triangle beyond the pad: a single wet corner can flood its face.
pub(crate) fn town_drains(data: &crate::Content) -> BTreeSet<(i32, i32)> {
    let step = Pool::STEP;
    let mut drains = BTreeSet::new();
    for r in &data.rooms {
        // Outposts and extra households arrive after the road survey.
        // Reopening a save must not change the catchments under those roads.
        if matches!(r.portal, crate::Portal::Sea)
            || (matches!(r.portal, crate::Portal::Trail)
                && !data.settlements.iter().any(|t| t.center == r.key))
            || r.key.contains("-home-")
        {
            continue;
        }
        let radius = r.width.hypot(r.depth) / 2. + 6. + step * std::f64::consts::SQRT_2;
        let range = |x: f64| {
            ((x - radius) / step).ceil() as i32..=((x + radius) / step).floor() as i32
        };
        for i in range(r.x) {
            for j in range(r.y) {
                if (f64::from(i) * step - r.x).hypot(f64::from(j) * step - r.y) <= radius {
                    drains.insert((i, j));
                }
            }
        }
    }
    drains
}

fn resolve_pools(seed: u64, coarse: &[usize], drains: &BTreeSet<(i32, i32)>) -> Vec<Pool> {
    let step = Pool::STEP;
    let bounds = |axis: fn(Point) -> f64| {
        let coords = coarse.iter().map(|&i| axis(node(i)));
        let lo = coords.clone().reduce(f64::min).unwrap() - STEP;
        let hi = coords.reduce(f64::max).unwrap() + STEP;
        ((lo / step).floor() * step, (hi / step).ceil() * step)
    };
    let ((x0, x1), (y0, y1)) = (bounds(|p| p.0), bounds(|p| p.1));
    let (w, h) = (
        ((x1 - x0) / step) as usize + 1,
        ((y1 - y0) / step) as usize + 1,
    );
    let at = |i: usize| (x0 + (i % w) as f64 * step, y0 + (i / w) as f64 * step);
    let drained = |i| {
        let (x, y) = at(i);
        drains.contains(&((x / step) as i32, (y / step) as i32))
    };
    let ground: Vec<_> = (0..w * h)
        .map(|i| if drained(i) { 0 } else { elevation(seed, at(i)) })
        .collect();
    let adjacent = |i| {
        neighbors(i, w, h)
            // Match the diagonal of the terrain triangles.
            .filter(|&j| (i % w).cmp(&(j % w)) != (i / w).cmp(&(j / w)))
            .map(|j| (j, i32::MIN))
            .collect()
    };
    let outlets = (0..w * h).filter(|&i| {
        let (x, y) = (i % w, i / w);
        x == 0 || x == w - 1 || y == 0 || y == h - 1 || drained(i)
    });
    let fine = Flood::solve(&ground, outlets, adjacent);
    depressions(&fine, &ground, adjacent)
        .into_iter()
        .filter_map(|mut wet| {
            let bottom = *wet.iter().min_by_key(|&&i| ground[i])?;
            let level = fine.level[bottom];
            // A pool must have both room and depth. Shallower hollows can
            // still colour the wet ground without becoming open water.
            if wet.len() < 4 || level - ground[bottom] < 300 {
                return None;
            }
            let centre = at(bottom);
            let belongs = coarse.iter().any(|&i| {
                let (x, y) = node(i);
                (centre.0 - x).abs().max((centre.1 - y).abs()) <= STEP
            });
            wet.sort_unstable();
            belongs.then_some(Pool {
                level: f64::from(level) / 100.,
                centre,
                origin: (x0, y0),
                width: w,
                wet,
            })
        })
        .collect()
}

// Spring renewal was calibrated against saturated regional contributing
// area at the survey spacing. Keep that runoff proxy independent of short
// surface diversions around saddles and open-water shorelines.
fn recharge_area(seed: u64) -> Vec<u32> {
    let ground: Vec<_> = (0..W * H)
        .map(|i| elevation(seed, point(i)).max(0))
        .collect();
    let adjacent = |i| neighbors(i, W, H).map(|j| (j, i32::MIN)).collect();
    let flood = Flood::solve(&ground, (0..W * H).filter(|&i| ground[i] == 0), adjacent);
    let mut area: Vec<_> = ground.iter().map(|&z| u32::from(z > 0)).collect();
    for &i in flood.order.iter().rev().filter(|&&i| ground[i] > 0) {
        let grade = |j: usize| {
            let diagonal = i % W != j % W && i / W != j / W;
            i64::from(flood.level[i] - flood.level[j]) * if diagonal { 707 } else { 1000 }
        };
        let mut outlet = flood.downstream[i];
        let mut best = 0;
        for j in neighbors(i, W, H) {
            let slope = grade(j);
            if slope > best {
                best = slope;
                outlet = j;
            }
        }
        area[outlet] += area[i];
    }
    for (area, height) in area.iter_mut().zip(ground) {
        if height == 0 {
            *area = 0;
        }
    }
    area
}

// The headwaters and survey bounds of the two basins being incised. Bounds
// keep a different seed's spill path from cutting into a neighbouring basin.
const SPILLWAY_BASINS: [(Point, [f64; 4]); 2] = [
    ((2600., -3000.), [1600., 4100., -7650., -2650.]),
    ((19600., -2200.), [19450., 22250., -2500., 1700.]),
];
const MIN_BED_SLOPE: f64 = 0.0005;
const BANK_REACH: f64 = 50.;

/// A piecewise linear bed along an existing drainage reach, following the
/// reach's own winding course.
pub struct Spillway {
    pub a: Point,
    pub b: Point,
    /// Points down the course, and the bed's height at each.
    course: Vec<Point>,
    heights: Vec<f64>,
}

impl Spillway {
    /// Where the bed's centreline is at `t`, from 0 at `a` to 1 at `b`.
    pub fn at(&self, t: f64) -> Point {
        let end = self.course.len() - 1;
        let k = t.clamp(0., 1.) * end as f64;
        let i = k as usize;
        let p = self.course[i];
        self.course.get(i + 1).map_or(p, |q| {
            (p.0 + (q.0 - p.0) * k.fract(), p.1 + (q.1 - p.1) * k.fract())
        })
    }

    pub fn samples(&self) -> impl Iterator<Item = (f64, f64)> + '_ {
        let steps = self.heights.len() - 1;
        self.heights
            .iter()
            .enumerate()
            .map(move |(k, &height)| (k as f64 / steps as f64, height))
    }

    pub fn bed(&self, t: f64) -> f64 {
        let end = self.heights.len() - 1;
        let k = t.clamp(0., 1.) * end as f64;
        let i = k as usize;
        let a = self.heights[i];
        self.heights
            .get(i + 1)
            .map_or(a, |b| a + (b - a) * k.fract())
    }

    /// Distance from a point to the bed's centreline, and how far down the
    /// bed the nearest point is.
    fn project(&self, x: f64, y: f64) -> (f64, f64) {
        let near = |p: Point, q: Point| {
            let (dx, dy) = (q.0 - p.0, q.1 - p.1);
            let (u, v) = (x - p.0, y - p.1);
            let s = ((u * dx + v * dy) / (dx * dx + dy * dy).max(1e-9)).clamp(0., 1.);
            ((u - dx * s).hypot(v - dy * s), s)
        };
        // The course strays a few tens of metres from its chord at most.
        if near(self.a, self.b).0 > BANK_REACH + 60. {
            return (f64::MAX, 0.);
        }
        let steps = (self.course.len() - 1) as f64;
        self.course
            .windows(2)
            .enumerate()
            .map(|(k, w)| {
                let (distance, s) = near(w[0], w[1]);
                (distance, (k as f64 + s) / steps)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap_or((f64::MAX, 0.))
    }
}

fn spillways(
    seed: u64,
    area: &[u32],
    downstream: &[usize],
    bends: &BTreeMap<usize, Bend>,
) -> BTreeMap<usize, Spillway> {
    let mut beds = BTreeMap::new();
    for (head, [left, right, north, south]) in SPILLWAY_BASINS {
        let start = node_index(head);
        if area[start] < 28 {
            continue;
        }
        let mut course = vec![start];
        while let Some(&i) = course.last() {
            let j = downstream[i];
            if j == i {
                break;
            }
            let (x, y) = node(j);
            if !(left..=right).contains(&x) || !(north..=south).contains(&y) {
                course.clear();
                break;
            }
            course.push(j);
        }

        let natural = |(x, y)| ground::natural(seed, x, y).min(relief(seed, x, y));
        let mut last = natural(node(start));
        for pair in course.windows(2) {
            let (i, j) = (pair[0], pair[1]);
            let (a, b) = (node(i), node(j));
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let run = dx.hypot(dy);
            let steps = (run / 4.).ceil() as usize;
            let fall = MIN_BED_SLOPE * run / steps as f64;
            let (mut course, mut heights) = (vec![a], vec![last]);
            for k in 1..=steps {
                let at = curve(bends.get(&i), a, b, k as f64 / steps as f64);
                // Carry the previous low point through the next saddle. A
                // small minimum fall avoids a level reach even in a hollow.
                last = natural(at).min(last - fall);
                course.push(at);
                heights.push(last);
            }
            beds.insert(
                i,
                Spillway {
                    a,
                    b,
                    course,
                    heights,
                },
            );
        }
    }
    beds
}

fn node_index((x, y): Point) -> usize {
    ((y + 13000.) / STEP).round() as usize * W + ((x + 11000.) / STEP).round() as usize
}

/// Drainage cells a channel must gather before it is a stream anyone sees.
pub const STREAM_CELLS: u32 = 28;

/// How one channel bends between its two lattice nodes: Hermite tangents
/// shared with its neighbours, so a watercourse turns through a node instead
/// of kinking at it, and the flow it widens towards.
#[derive(Clone, Copy)]
struct Bend {
    m0: Point,
    m1: Point,
    /// Cells of the channel this one runs into, when it is that channel's
    /// main stem; its own cells otherwise.
    cells_out: u32,
}

fn wobble(x: f64, z: f64) -> f64 {
    ((x * 0.043).sin() + (z * 0.037 + 1.3).sin() + (x * 0.011 + z * 0.017).sin()) * 0.5
}

/// The line water takes from `a` to `b`: the channel's sweep through its
/// nodes when it has one, with small meanders on top.
fn curve(bend: Option<&Bend>, a: Point, b: Point, t: f64) -> Point {
    let (dx, dz) = (b.0 - a.0, b.1 - a.1);
    let len = dx.hypot(dz).max(1.);
    let (px, pz) = match bend {
        Some(bend) => {
            let (t2, t3) = (t * t, t * t * t);
            let (h00, h10) = (2. * t3 - 3. * t2 + 1., t3 - 2. * t2 + t);
            let (h01, h11) = (-2. * t3 + 3. * t2, t3 - t2);
            (
                h00 * a.0 + h10 * bend.m0.0 + h01 * b.0 + h11 * bend.m1.0,
                h00 * a.1 + h10 * bend.m0.1 + h01 * b.1 + h11 * bend.m1.1,
            )
        }
        None => (a.0 + dx * t, a.1 + dz * t),
    };
    let scale = len.min(200.) * 0.045;
    let envelope = (std::f64::consts::PI * t).sin().powi(2);
    let off = wobble(a.0 + dx * t, a.1 + dz * t) * scale * envelope;
    (px - dz / len * off, pz + dx / len * off)
}

fn bends(area: &[u32], downstream: &[usize]) -> BTreeMap<usize, Bend> {
    // The main stem into each node: its largest tributary.
    let mut main = vec![usize::MAX; area.len()];
    for i in 0..area.len() {
        let j = downstream[i];
        if j != i && j != usize::MAX && (main[j] == usize::MAX || area[i] > area[main[j]]) {
            main[j] = i;
        }
    }
    let mut out = BTreeMap::new();
    for i in 0..area.len() {
        let j = downstream[i];
        if j == i || j == usize::MAX || area[i] < 20 {
            continue;
        }
        let (a, b) = (node(i), node(j));
        let chord = (b.0 - a.0, b.1 - a.1);
        let len = chord.0.hypot(chord.1).max(1.);
        let m0 = if main[i] == usize::MAX {
            chord
        } else {
            let p = node(main[i]);
            ((b.0 - p.0) / 2., (b.1 - p.1) / 2.)
        };
        let k = downstream[j];
        let onward = (k != j && k != usize::MAX).then(|| node(k));
        let (m1, cells_out) = match onward {
            None => (chord, area[i]),
            Some(c) if main[j] == i => (((c.0 - a.0) / 2., (c.1 - a.1) / 2.), area[j]),
            // A tributary swings downstream as it comes in.
            Some(c) => {
                let next = (c.0 - b.0, c.1 - b.1);
                let n = next.0.hypot(next.1).max(1.);
                let d = (chord.0 / len + next.0 / n, chord.1 / len + next.1 / n);
                let dl = d.0.hypot(d.1).max(0.2);
                ((d.0 / dl * len, d.1 / dl * len), area[i])
            }
        };
        out.insert(i, Bend { m0, m1, cells_out });
    }
    out
}

pub struct Drainage {
    bends: BTreeMap<usize, Bend>,
    area: Vec<u32>,
    downstream: Vec<usize>,
    spillways: BTreeMap<usize, Spillway>,
    pools: Vec<Pool>,
    wet_ground: Vec<usize>,
    recharge_area: std::sync::OnceLock<Vec<u32>>,
    seed: u64,
}

impl Drainage {
    #[cfg(test)]
    pub(crate) fn new(seed: u64, data: &crate::Content) -> Self {
        Self::survey(seed, &town_drains(data))
    }

    pub(crate) fn survey(seed: u64, drains: &BTreeSet<(i32, i32)>) -> Self {
        let points: Vec<_> = (0..W * H).map(node).collect();
        let ground: Vec<_> = points.iter().map(|&p| elevation(seed, p)).collect();
        let mut saddles = vec![[i32::MIN; 4]; W * H];
        let forward = [1, W - 1, W, W + 1];
        for i in 0..W * H {
            for j in neighbors(i, W, H).filter(|&j| j > i) {
                if ground[i] <= 0 && ground[j] <= 0 {
                    continue;
                }
                let (a, b) = (points[i], points[j]);
                let at = |t| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                let slot = forward.iter().position(|&d| i + d == j).unwrap();
                saddles[i][slot] = [0.25, 0.5, 0.75]
                    .into_iter()
                    .map(|t| elevation(seed, at(t)))
                    .max()
                    .unwrap();
            }
        }
        let adjacent = |i| {
            neighbors(i, W, H)
                .map(|j| {
                    let (a, b) = (i.min(j), i.max(j));
                    let slot = forward.iter().position(|&d| a + d == b).unwrap();
                    (j, saddles[a][slot])
                })
                .collect()
        };
        let outlets = (0..W * H).filter(|&i| ground[i] <= 0);
        let mut flood = Flood::solve(&ground, outlets, adjacent);
        let mut area: Vec<_> = ground.iter().map(|&z| u32::from(z > 0)).collect();
        // Descend by grade when it is possible without crossing a higher
        // saddle. On flats, use the already settled spill path.
        for &i in flood.order.iter().rev().filter(|&&i| ground[i] > 0) {
            let (x, y) = points[i];
            let mut best = 0.;
            for (j, saddle) in adjacent(i) {
                if saddle > flood.level[i] || flood.level[j] >= flood.level[i] {
                    continue;
                }
                let (u, v) = points[j];
                let grade =
                    f64::from(flood.level[i] - flood.level[j].max(0)) / (x - u).hypot(y - v);
                if grade > best {
                    best = grade;
                    flood.downstream[i] = j;
                }
            }
            area[flood.downstream[i]] += area[i];
        }
        let mut pools: Vec<_> = depressions(&flood, &ground, adjacent)
            .into_iter()
            .filter(|wet| wet.iter().any(|&i| flood.level[i] - ground[i] >= 150))
            .flat_map(|wet| resolve_pools(seed, &wet, drains))
            .collect();
        pools.sort_by(|a, b| {
            a.centre
                .0
                .total_cmp(&b.centre.0)
                .then(a.centre.1.total_cmp(&b.centre.1))
                .then(b.level.total_cmp(&a.level))
        });
        pools.dedup_by_key(|p| p.centre);
        let wet_ground = ground
            .iter()
            .enumerate()
            .filter_map(|(i, &z)| (z > 0 && flood.level[i] - z >= 150).then_some(i))
            .collect();
        let bends = bends(&area, &flood.downstream);
        let spillways = spillways(seed, &area, &flood.downstream, &bends);
        Self {
            bends,
            area,
            spillways,
            downstream: flood.downstream,
            pools,
            wet_ground,
            recharge_area: std::sync::OnceLock::new(),
            seed,
        }
    }

    pub fn channels(&self) -> impl Iterator<Item = (Point, Point, u32)> + '_ {
        self.area.iter().enumerate().filter_map(|(i, &n)| {
            let j = self.downstream[i];
            (n >= 20 && i != j).then(|| (node(i), node(j), n))
        })
    }

    /// Survey once per neighbourhood, then test many possible house lots.
    /// Include the far corner of a lake triangle and sample the curved
    /// channel (not the chord between drainage nodes).
    pub(crate) fn water_near(
        &self,
        (x, y): Point,
        range: f64,
        pad: f64,
    ) -> impl Fn(f64, f64) -> bool {
        let mut discs = Vec::new();
        let mut add = |(u, v): Point, radius: f64| {
            let limit = pad + radius;
            if (x - u).abs().max((y - v).abs()) <= range + limit {
                discs.push((u, v, limit * limit));
            }
        };
        for p in self.pools().flat_map(Pool::wet_vertices) {
            add(p, Pool::STEP * std::f64::consts::SQRT_2);
        }
        for (a, b, cells) in self.channels() {
            if cells < STREAM_CELLS || (a.0 - x).abs().max((a.1 - y).abs()) > range + pad + 3. * STEP {
                continue;
            }
            for k in 0..=64 {
                let t = f64::from(k) / 64.;
                // Allow for the broader Reach burn, gravel banks and the
                // interval between successive samples.
                add(self.course(a, b, t), self.width_at(a, b, cells, t) * 0.5 + 5.);
            }
        }
        move |u, v| {
            discs.iter().any(|&(a, b, r2)| (u - a).powi(2) + (v - b).powi(2) <= r2)
        }
    }

    fn bend(&self, a: Point, b: Point) -> Option<&Bend> {
        let i = node_index(a);
        (i < W * H && node(i) == a && node(self.downstream[i]) == b)
            .then(|| self.bends.get(&i))
            .flatten()
    }

    /// The line the water takes from `a` to `b`, at `t` from 0 to 1. A
    /// channel of this drainage curves through its nodes in one continuous
    /// sweep with small meanders on top; any other pair of points gets the
    /// meanders alone. Banks, falls, crossings and the catchment's relief all
    /// follow this one line.
    pub fn course(&self, a: Point, b: Point, t: f64) -> Point {
        curve(self.bend(a, b), a, b, t)
    }

    /// Width of the water at `t` along the channel from `a` to `b`, in
    /// metres: a main stem widens steadily into the reach below it.
    pub fn width_at(&self, a: Point, b: Point, cells: u32, t: f64) -> f64 {
        let own = crate::crossings::stream_width(cells);
        let steady = match self.bend(a, b) {
            Some(bend) if bend.cells_out > cells => {
                let out = crate::crossings::stream_width(bend.cells_out);
                own + (out - own) * smooth(t)
            }
            _ => own,
        };
        // Uneven banks: the water ebbs and widens against the land. Both
        // ends keep the steady width so reaches meet exactly.
        let (x, z) = self.course(a, b, t);
        let envelope = (std::f64::consts::PI * t).sin().powi(2);
        steady * (1. + 0.2 * wobble(x * 2.3, z * 2.3) * envelope)
    }

    /// For a tributary, the width of the bigger water it runs into at `b`.
    pub fn joins(&self, a: Point, b: Point) -> Option<f64> {
        let bend = self.bend(a, b)?;
        let (i, j) = (node_index(a), node_index(b));
        (self.downstream[j] != j && bend.cells_out == self.area[i] && self.area[j] >= STREAM_CELLS)
            .then(|| crate::crossings::stream_width(self.area[j]))
    }

    pub fn spillways(&self) -> impl Iterator<Item = &Spillway> {
        self.spillways.values()
    }

    pub fn spillway(&self, a: Point) -> Option<&Spillway> {
        self.spillways.get(&node_index(a)).filter(|bed| bed.a == a)
    }

    /// Incise the banks around the same bed that supplies the water profile.
    /// The nearest reach owns the floor at a bend.
    pub fn spillway_ground(&self, x: f64, y: f64, height: f64) -> f64 {
        if !SPILLWAY_BASINS
            .iter()
            .any(|&(_, [left, right, north, south])| {
                (left - BANK_REACH..=right + BANK_REACH).contains(&x)
                    && (north - BANK_REACH..=south + BANK_REACH).contains(&y)
            })
        {
            return height;
        }
        let centre = node_index((x, y));
        let mut nearest = BANK_REACH;
        let mut floor = height;
        for row in centre / W - 2..=centre / W + 2 {
            for col in centre % W - 2..=centre % W + 2 {
                if let Some(bed) = self.spillways.get(&(row * W + col)) {
                    let (distance, t) = bed.project(x, y);
                    if distance < nearest {
                        nearest = distance;
                        floor = bed.bed(t);
                    }
                }
            }
        }
        let bank = smooth((nearest - 6.) / (BANK_REACH - 6.));
        height + (floor - height).min(0.) * (1. - bank)
    }

    pub fn pools(&self) -> impl Iterator<Item = &Pool> {
        self.pools.iter()
    }

    /// Low ground that holds runoff, including hollows too shallow for ponds.
    pub fn wet_ground(&self) -> impl Iterator<Item = Point> + '_ {
        self.wet_ground.iter().copied().map(node)
    }

    /// Centres of the land cells whose water leaves through the cell nearest
    /// `(x, y)`, that cell included: one stream's whole catchment on the
    /// drainage lattice. Empty when the point is off the map or in the sea.
    pub fn catchment(&self, x: f64, y: f64) -> Vec<(f64, f64)> {
        let (cx, cy) = (((x + 11000.) / STEP).round(), ((y + 13000.) / STEP).round());
        if cx < 0. || cy < 0. || cx >= W as f64 || cy >= H as f64 {
            return vec![];
        }
        let outlet = cy as usize * W + cx as usize;
        if self.downstream[outlet] == outlet {
            return vec![];
        }
        (0..W * H)
            .filter(|&start| {
                let mut i = start;
                // Every land cell reaches the sea in fewer steps than there are cells.
                for _ in 0..W * H {
                    if i == outlet {
                        return true;
                    }
                    let next = self.downstream[i];
                    if next == i || next == usize::MAX {
                        return false;
                    }
                    i = next;
                }
                false
            })
            .map(point)
            .collect()
    }

    // Snap to the strongest local drainage within two cells of the surveyed spring.
    fn catchment_ha(&self, site: &Landmark) -> u32 {
        let x = ((site.x + 11000.) / STEP).round() as usize;
        let y = ((site.y + 13000.) / STEP).round() as usize;
        if x >= W || y >= H {
            return 0;
        }
        let center = y * W + x;
        let recharge = self.recharge_area.get_or_init(|| recharge_area(self.seed));
        neighbors(center, W, H)
            .flat_map(|i| neighbors(i, W, H))
            .filter(|&i| {
                let (x, y) = point(i);
                (site.x - x).hypot(site.y - y) <= STEP * 2.
            })
            .map(|i| recharge[i] * 4)
            .max()
            .unwrap_or(0)
    }

    pub fn renewal(&self, seed: u64, day: u64, r: &Resource, site: &Landmark) -> usize {
        if matches!(r.key.as_str(), "wild-berries" | "potatoes") {
            return (r.renew as u128 * land_crop_percent(day % 365) as u128 / 100) as usize;
        }
        if r.key != "spring-water" {
            return r.renew;
        }
        let ha = self.catchment_ha(site).min(200);
        // A small perennial contribution plus delayed infiltration over three days.
        let rain: u32 = (1..=3)
            .map(|lag| rain_mm(seed, day.wrapping_sub(lag)))
            .sum();
        let percent = (12 + ha / 5 + rain * 3).min(100);
        (r.renew as u128 * percent as u128 / 100) as usize
    }
}

/// Share of the daily renewal that berries and potatoes get on `doy` (day of the
/// year, `day % 365`, where day 0 is 1 January as in the ecology code). Nothing
/// regrows from November (day 334) through May (day 150); it ramps up to full
/// by day 196, holds to day 243, then ramps down to nothing by day 334.
fn land_crop_percent(doy: u64) -> u64 {
    match doy {
        151..=195 => (doy - 151) * 100 / 45,
        196..=243 => 100,
        244..=333 => (334 - doy) * 100 / 91,
        _ => 0,
    }
}

/// Local scenario forcing, including the two days preceding the start.
pub fn rain_mm(seed: u64, day: u64) -> u32 {
    let roll = draw(seed, 8810, day) % 100;
    match roll {
        0..=34 => 0,
        35..=79 => 1 + (roll as u32 - 35) / 9,
        _ => 6 + (roll as u32 - 80),
    }
}

#[cfg(test)]
mod course_tests {
    use super::*;

    #[test]
    fn town_pads_drain_and_school_clears_the_burn() {
        let data = crate::Content::parse(crate::layout::village_toml()).unwrap();
        for seed in [42, 123, 4, 7] {
            let d = Drainage::new(seed, &data);
            for room in &data.rooms {
                let pad = room.width.hypot(room.depth) * 0.5 + 3.;
                if !room.outdoor {
                    let clearance = pad + Pool::STEP * std::f64::consts::SQRT_2;
                    let flooded = d.pools().flat_map(Pool::wet_vertices)
                        .any(|(x, y)| (room.x - x).hypot(room.y - y) < clearance);
                    assert!(!flooded, "{} in lake on {seed}", room.key);
                }
                if matches!(room.key.as_str(), crate::school::SCHOOLHOUSE | crate::school::SCHOOL_YARD) {
                    let wet = d.water_near((room.x, room.y), 0., pad);
                    assert!(!wet(room.x, room.y), "{} on {seed}", room.key);
                }
            }
        }
    }

    #[test]
    fn watercourses_turn_through_their_nodes_without_a_kink() {
        let data = crate::Content::parse(crate::layout::village_toml()).unwrap();
        let d = Drainage::new(42, &data);
        let (mut joins, mut widest) = (0, 0u32);
        let streams: Vec<_> = d.channels().filter(|c| c.2 >= STREAM_CELLS).collect();
        for &(a, b, cells) in &streams {
            widest = widest.max(cells);
            assert_eq!(d.course(a, b, 0.), a);
            let end = d.course(a, b, 1.);
            assert!((end.0 - b.0).hypot(end.1 - b.1) < 1e-6);
            let Some(&(_, c, below)) = streams.iter().find(|n| n.0 == b) else {
                continue;
            };
            let (here, next) = (d.bend(a, b).unwrap(), d.bend(b, c).unwrap());
            // The main stem leaves a node heading the way it arrived, as wide.
            if here.cells_out == below {
                joins += 1;
                assert_eq!(here.m1, next.m0);
                let gap = d.width_at(a, b, cells, 1.) - d.width_at(b, c, below, 0.);
                assert!(gap.abs() < 1e-9);
            }
        }
        assert!(joins > 50, "{joins} continuous joins");
        // A river is several times the width of the burns that feed it.
        assert!(crate::crossings::stream_width(widest) > 3. * crate::crossings::stream_width(STREAM_CELLS));
        assert!(streams.iter().any(|&(a, b, _)| d.joins(a, b).is_some()));
    }
}

/// A gently wandering line between two points that are not a channel of any
/// drainage: the meanders of `Drainage::course` on a straight chord.
pub fn plain_course(a: Point, b: Point, t: f64) -> Point {
    curve(None, a, b, t)
}
