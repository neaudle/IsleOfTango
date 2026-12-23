//! Regional surface drainage. Surveyed sites remain in their authored positions.
use super::{ground, relief, smooth};
use crate::{Landmark, Resource, draw};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BinaryHeap},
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

fn resolve_pools(seed: u64, coarse: &[usize]) -> Vec<Pool> {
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
    let ground: Vec<_> = (0..w * h).map(|i| elevation(seed, at(i))).collect();
    let adjacent = |i| {
        neighbors(i, w, h)
            // Match the diagonal of the terrain triangles.
            .filter(|&j| (i % w).cmp(&(j % w)) != (i / w).cmp(&(j / w)))
            .map(|j| (j, i32::MIN))
            .collect()
    };
    let outlets = (0..w * h).filter(|&i| {
        let (x, y) = (i % w, i / w);
        x == 0 || x == w - 1 || y == 0 || y == h - 1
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

/// A piecewise linear bed along an existing drainage reach.
pub struct Spillway {
    pub a: Point,
    pub b: Point,
    heights: Vec<f64>,
}

impl Spillway {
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

    fn project(&self, x: f64, y: f64) -> (f64, f64) {
        let (dx, dy) = (self.b.0 - self.a.0, self.b.1 - self.a.1);
        let (x, y) = (x - self.a.0, y - self.a.1);
        let t = ((x * dx + y * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
        ((x - dx * t).hypot(y - dy * t), t)
    }
}

fn spillways(seed: u64, area: &[u32], downstream: &[usize]) -> BTreeMap<usize, Spillway> {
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
            let mut heights = vec![last];
            for k in 1..=steps {
                let t = k as f64 / steps as f64;
                // Carry the previous low point through the next saddle. A
                // small minimum fall avoids a level reach even in a hollow.
                last = natural((a.0 + dx * t, a.1 + dy * t)).min(last - fall);
                heights.push(last);
            }
            beds.insert(i, Spillway { a, b, heights });
        }
    }
    beds
}

fn node_index((x, y): Point) -> usize {
    ((y + 13000.) / STEP).round() as usize * W + ((x + 11000.) / STEP).round() as usize
}

pub struct Drainage {
    area: Vec<u32>,
    downstream: Vec<usize>,
    spillways: BTreeMap<usize, Spillway>,
    pools: Vec<Pool>,
    wet_ground: Vec<usize>,
    recharge_area: std::sync::OnceLock<Vec<u32>>,
    seed: u64,
    #[cfg(test)]
    filled: Vec<i32>,
}

impl Drainage {
    pub(crate) fn new(seed: u64) -> Self {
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
            .flat_map(|wet| resolve_pools(seed, &wet))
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
        let spillways = spillways(seed, &area, &flood.downstream);
        Self {
            area,
            spillways,
            downstream: flood.downstream,
            pools,
            wet_ground,
            recharge_area: std::sync::OnceLock::new(),
            seed,
            #[cfg(test)]
            filled: flood.level,
        }
    }

    pub fn channels(&self) -> impl Iterator<Item = (Point, Point, u32)> + '_ {
        self.area.iter().enumerate().filter_map(|(i, &n)| {
            let j = self.downstream[i];
            (n >= 20 && i != j).then(|| (node(i), node(j), n))
        })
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
    pub fn catchment_ha(&self, site: &Landmark) -> u32 {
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
        if matches!(r.key.as_str(), "wild-berries" | "sea-beet") {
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

/// Share of the daily renewal that berries and sea beet get on `doy` (day of the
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

#[test]
fn every_upland_drains_once() {
    for seed in [5, 7, 42, 91] {
        let d = Drainage::new(seed);
        let mut land = 0;
        let mut discharged = 0;
        for (i, &j) in d.downstream.iter().enumerate() {
            if i == j {
                discharged += d.area[i];
            } else {
                land += 1;
                assert!(d.area[j] >= d.area[i]);
            }
        }
        assert_eq!(land, discharged);
        assert!(d.channels().count() > 100);
        assert!(
            d.pools()
                .any(|p| (p.centre.0 - 13600.).hypot(p.centre.1 + 900.) < 150.)
        );
    }
}

#[test]
fn target_basins_branch_and_reach_the_sea() {
    let seed = 42;
    let d = Drainage::new(seed);
    // Representative channels west of Magazine Tunnels and above Lantern Bay.
    for (start, shore) in [
        ((2600., -3000.), (3200., -7000.)),
        ((19600., -2200.), (21600., 1200.)),
    ] {
        let index = |p| (0..W * H).find(|&i| point(i) == p).unwrap();
        let (mut i, outlet) = (index(start), index(shore));
        let start_height = elevation(seed, node(i));
        assert!(d.area[i] >= 28);
        let mut joined = false;
        let mut count = 0;
        let mut previous_bed = None;
        while d.downstream[i] != i {
            let j = d.downstream[i];
            let bed = d.spillway(node(i)).unwrap();
            assert_eq!(bed.b, node(j));
            if let Some(previous) = previous_bed {
                assert_eq!(bed.bed(0.), previous, "bed seams at {:?}", node(i));
            }
            let ((x, y), (u, v)) = (bed.a, bed.b);
            let mut last = f64::INFINITY;
            for (t, height) in bed.samples() {
                assert!(height < last, "uphill bed at {:?}", bed.a);
                let (px, py) = (x + (u - x) * t, y + (v - y) * t);
                let natural = relief(seed, px, py);
                assert!(height <= natural + 1e-8, "bed fills at ({px}, {py})");
                let incised = d.spillway_ground(px, py, natural);
                assert!(
                    (incised - height).abs() < 1e-8,
                    "bed mismatch at ({px}, {py})"
                );
                last = height;
            }
            previous_bed = Some(bed.bed(1.));
            assert!(
                d.filled[j] <= d.filled[i],
                "uphill hydraulic grade at {:?}",
                node(i)
            );
            for t in [0.25, 0.5, 0.75] {
                assert!(elevation(seed, (x + (u - x) * t, y + (v - y) * t)) <= d.filled[i]);
            }
            joined |= neighbors(j, W, H)
                .any(|k| k != i && k != j && d.downstream[k] == j && d.area[k] >= 20);
            i = j;
            count += 1;
            assert!(count < W * H, "cycle");
        }
        assert!(previous_bed.unwrap() <= 0., "bed enters the sea");
        assert!(joined, "trunk has a contributing tributary");
        assert_eq!(i, outlet);
        assert!(elevation(seed, node(i)) <= 0 && start_height > 6000);
    }

    for ((x, y), radius) in [
        ((1960., -3680.), 400.),
        ((20200., -1600.), 400.),
        ((13600., -900.), 120.),
    ] {
        let pool = d
            .pools()
            .find(|p| (p.centre.0 - x).hypot(p.centre.1 - y) < radius)
            .unwrap();
        assert!(pool.wet_vertices().count() >= 4);
        assert!(
            pool.wet_vertices()
                .all(|p| elevation(seed, p) < (pool.level * 100.).round() as i32)
        );
        assert!(pool.level - relief(seed, pool.centre.0, pool.centre.1) >= 2.99);
    }

    // Preserve the calibrated spring yield while the surface reaches move.
    let sim = crate::Sim::new(seed, crate::VILLAGE);
    let data = &sim.state().data;
    let water = data
        .resources
        .iter()
        .find(|resource| resource.key == "spring-water")
        .unwrap();
    let spring = &data.landmarks[water.site];
    assert_eq!(spring.name, "Hot Springs");
    assert_eq!(d.catchment_ha(spring), 428);
}

#[test]
fn land_crops_rest_in_winter() {
    let sim = crate::Sim::new(5, crate::VILLAGE);
    let res = &sim.s.data.resources;
    for key in ["wild-berries", "sea-beet"] {
        let r = res.iter().find(|r| r.key == key).unwrap();
        let site = &sim.s.data.landmarks[r.site];
        assert_eq!(sim.drainage.renewal(5, 15, r, site), 0, "{key} in January");
        assert_eq!(
            sim.drainage.renewal(5, 365 + 15, r, site),
            0,
            "{key} next January"
        );
        assert_eq!(
            sim.drainage.renewal(5, 359, r, site),
            0,
            "{key} in December"
        );
        assert!(sim.drainage.renewal(5, 200, r, site) > 0, "{key} in July");
    }
    let r = res.iter().find(|r| r.key == "spring-water").unwrap();
    let site = &sim.s.data.landmarks[r.site];
    let ha = sim.drainage.catchment_ha(site).min(200);
    for day in [15, 200] {
        let rain: u32 = (1..=3).map(|lag| rain_mm(5, day - lag)).sum();
        let percent = (12 + ha / 5 + rain * 3).min(100);
        let want = (r.renew as u128 * percent as u128 / 100) as usize;
        assert_eq!(
            sim.drainage.renewal(5, day, r, site),
            want,
            "spring day {day}"
        );
    }
}

#[test]
fn recharge_tracks_elapsed_rain_and_limits_pumping() {
    let mut sim = crate::Sim::new(5, crate::VILLAGE);
    let id = sim
        .s
        .data
        .resources
        .iter()
        .position(|r| r.key == "spring-water")
        .unwrap();
    let r = &sim.s.data.resources[id];
    let site = &sim.s.data.landmarks[r.site];
    let supply: Vec<_> = (1..=30)
        .map(|day| sim.drainage.renewal(5, day, r, site))
        .collect();
    assert!(supply.iter().all(|&kg| kg <= r.renew));
    assert!(supply.iter().min() < supply.iter().max());
    let initial = sim.s.resources[id].source;
    sim.advance(30 * 1440);
    let pumped = sim.s.stats.harvested[id];
    let rained = supply.iter().sum::<usize>();
    assert_eq!(sim.s.resources[id].source + pumped, initial + rained);
    eprintln!(
        "spring month: {pumped} kg pumped against {rained} kg of recharge, {} kg left",
        sim.s.resources[id].source
    );
    // In an ordinary month the island pumps more than the rain puts back, so
    // the spring is being drawn down.
    assert!(pumped > rained, "{pumped} kg pumped, {rained} kg recharged");
    assert!(sim.s.resources[id].stored > 0);

    // Once the spring is nearly drawn down, the rain is what limits pumping:
    // nobody pumps what is not there, and the spring sits below a day's
    // recharge. Read it daily, since one full store pauses pumping.
    let r = &sim.s.data.resources[id];
    let low = 2 * r.renew;
    sim.s.resources[id].source = low;
    let before = sim.s.stats.harvested[id];
    let site = &sim.s.data.landmarks[r.site];
    let rained: usize = (31..=45)
        .map(|day| sim.drainage.renewal(5, day, r, site))
        .sum();
    let renew = r.renew;
    let mut lowest = usize::MAX;
    for day in 31..=45 {
        sim.advance(day * 1440);
        lowest = lowest.min(sim.s.resources[id].source);
    }
    let pumped = sim.s.stats.harvested[id] - before;
    assert_eq!(sim.s.resources[id].source + pumped, low + rained);
    eprintln!("drawn-down spring: lowest {lowest} kg, {pumped} kg pumped of {rained} kg");
    assert!(lowest < renew, "the spring never ran down to its recharge");
    assert!(sim.s.resources[id].stored > 0);
}
