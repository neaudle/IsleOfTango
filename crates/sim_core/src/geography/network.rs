//! A regional road network derived from the island's relief.
//!
//! Nothing here is authored. Given the seed, the settlements and the land
//! landmarks, a least-cost search over the relief decides where a road can go.
//! The cost is what a road builder would pay: climbing is charged quadratically
//! so roads wind round hills instead of over them, a side slope needs a
//! terrace so roads follow contours, wet shore ground costs extra, and existing
//! road is cheap to extend so new links merge into the network instead of
//! running beside it. Short water gaps are crossed by bridges (dear per metre,
//! dearer where deep, capped in length by the class of road), which is how a
//! road cuts across an inlet instead of going all the way round it. Inland
//! open water (the drainage model's pools: lakes, tarns, ponds) is never
//! crossed and never bridged: a road keeps a setback from the shore and goes
//! round.
//!
//! Settlements are joined first, every reachable landmark then branches off the
//! cheapest point of the existing network, and a detour check adds shortcuts
//! where the network makes travellers go the long way round, weighted by how
//! many people would use the link. Finally the lattice's zig-zags are relaxed
//! into curves. A finer survey fits each leg to the ground between junctions.
//! The resulting lines also set the routes and walking times to outposts.
mod survey;
use super::{Drainage, Pool, ground::Ground, relief};
use rayon::prelude::*;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

/// Grid pitch in metres. Roads are planned on this lattice, then relaxed.
pub const CELL: f64 = 200.;
const MIN_X: f64 = -12000.;
const MIN_Y: f64 = -9000.;
const COLS: usize = 220;
const ROWS: usize = 100;
/// Steepest grade a cart road is allowed, as rise over run.
const ROAD_GRADE: f64 = 0.12;
/// Steepest grade a foot track is allowed.
const TRACK_GRADE: f64 = 0.28;
/// Longest bridge in lattice cells of water crossed, per class of road.
const ROAD_SPAN: u8 = 4;
const TRACK_SPAN: u8 = 2;
/// A metre of bridge costs this many metres of ordinary road.
const BRIDGE_COST: f64 = 5.;
/// Existing road is this fraction of the price to build or widen again.
const REUSE: f64 = 0.25;
const NONE: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Settlement,
    Landmark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Class {
    /// Joins settlements. Gentle grades only.
    Road,
    /// A spur to a landmark. May climb harder.
    Track,
    /// Built later because the network forced a long detour.
    Shortcut,
}

impl Class {
    fn grade(self) -> f64 {
        if self == Class::Track {
            TRACK_GRADE
        } else {
            ROAD_GRADE
        }
    }
    fn span(self) -> u8 {
        if self == Class::Track {
            TRACK_SPAN
        } else {
            ROAD_SPAN
        }
    }
}

#[derive(Clone, Debug)]
pub struct Site {
    pub name: String,
    pub kind: Kind,
    /// Where the site really is.
    pub at: [f64; 2],
    /// The lattice point the road actually ends at, `None` if no road can reach.
    pub reached: Option<[f64; 3]>,
}

/// One planned run of road between two lattice points that are sites or junctions.
#[derive(Clone, Debug)]
pub struct Route {
    pub class: Class,
    pub from: String,
    pub to: String,
    pub points: Vec<[f64; 3]>,
    pub length_m: f64,
    pub ascent_m: f64,
    /// Steepest grade on the ground; bridge decks are graded by their abutments.
    pub max_grade: f64,
    /// Index pairs into `points`: the land abutments either side of each bridge.
    /// The points strictly between them are over water, at deck height.
    pub bridges: Vec<(usize, usize)>,
    pub bridge_m: f64,
}

#[derive(Clone, Debug, Default)]
pub struct RoadNetwork {
    pub sites: Vec<Site>,
    pub routes: Vec<Route>,
}

type Cell = (usize, usize);

fn centre(c: Cell) -> [f64; 2] {
    [
        MIN_X + (c.0 as f64 + 0.5) * CELL,
        MIN_Y + (c.1 as f64 + 0.5) * CELL,
    ]
}
fn cell_of(p: [f64; 2]) -> Option<Cell> {
    let (x, y) = ((p[0] - MIN_X) / CELL, (p[1] - MIN_Y) / CELL);
    (x >= 0. && y >= 0. && (x as usize) < COLS && (y as usize) < ROWS)
        .then(|| (x as usize, y as usize))
}
fn idx(c: Cell) -> usize {
    c.1 * COLS + c.0
}
/// Rounded decimetres, so points can be compared and kept in sets.
fn key(p: &[f64; 3]) -> (i64, i64) {
    ((p[0] * 10.).round() as i64, (p[1] * 10.).round() as i64)
}

/// Eight steps and eight knight moves, which break the lattice's 45 degree bias.
const MOVES: [(i32, i32); 16] = [
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (1, 1),
    (1, -1),
    (-1, 1),
    (-1, -1),
    (2, 1),
    (2, -1),
    (-2, 1),
    (-2, -1),
    (1, 2),
    (1, -2),
    (-1, 2),
    (-1, -2),
];

/// Open inland water on the 40 m grid the drainage model resolves its pools
/// on, widened by one grid step so a road keeps off the shore.
struct Lakes {
    wet: Vec<bool>,
}

impl Lakes {
    const W: usize = (COLS as f64 * CELL / Pool::STEP) as usize + 1;
    const H: usize = (ROWS as f64 * CELL / Pool::STEP) as usize + 1;

    fn new(drainage: &Drainage) -> Self {
        let mut wet = vec![false; Self::W * Self::H];
        for (x, y) in drainage.pools().flat_map(|p| p.wet_vertices()) {
            for (dx, dy) in (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy))) {
                let at = (x + f64::from(dx) * Pool::STEP, y + f64::from(dy) * Pool::STEP);
                if let Some(i) = Self::index(at.0, at.1) {
                    wet[i] = true;
                }
            }
        }
        Self { wet }
    }
    fn index(x: f64, y: f64) -> Option<usize> {
        let (col, row) = (
            ((x - MIN_X) / Pool::STEP).round(),
            ((y - MIN_Y) / Pool::STEP).round(),
        );
        (col >= 0. && row >= 0. && col < Self::W as f64 && row < Self::H as f64)
            .then(|| row as usize * Self::W + col as usize)
    }
    /// Is this point in a lake or on its shore?
    fn at(&self, x: f64, y: f64) -> bool {
        Self::index(x, y).is_some_and(|i| self.wet[i])
    }
    /// Does the straight line between two points touch a lake?
    fn between(&self, a: &[f64; 3], b: &[f64; 3]) -> bool {
        let n = ((a[0] - b[0]).hypot(a[1] - b[1]) / 20.).ceil().max(1.) as usize;
        (0..=n).any(|k| {
            let t = k as f64 / n as f64;
            self.at(a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)
        })
    }
    /// Does any of a lattice cell hold lake or shore?
    fn cell(&self, c: Cell) -> bool {
        let [x, y] = centre(c);
        let reach = (CELL / 2. / Pool::STEP).ceil() as i32;
        (-reach..=reach).any(|dy| {
            (-reach..=reach)
                .any(|dx| self.at(x + f64::from(dx) * Pool::STEP, y + f64::from(dy) * Pool::STEP))
        })
    }
}

struct Field {
    seed: u64,
    z: Vec<f64>,
    lakes: Lakes,
    /// Cells holding inland open water. No road enters and no bridge spans one.
    lake: Vec<bool>,
    /// Ground on the main island: only this can carry a road. Skerries and
    /// stacks offshore are land too, but a road cannot be built up from them.
    main: Vec<bool>,
    /// Cells already carrying road.
    road: Vec<bool>,
}

impl Field {
    fn new(seed: u64, drainage: &Drainage) -> Self {
        let lakes = Lakes::new(drainage);
        let lake = (0..COLS * ROWS)
            .map(|i| lakes.cell((i % COLS, i / COLS)))
            .collect();
        let mut z = Vec::with_capacity(COLS * ROWS);
        for y in 0..ROWS {
            for x in 0..COLS {
                let [px, py] = centre((x, y));
                z.push(relief(seed, px, py));
            }
        }
        let main = Self::mainland(&z);
        Self {
            seed,
            z,
            lakes,
            lake,
            main,
            road: vec![false; COLS * ROWS],
        }
    }
    /// The largest 8-connected body of dry cells.
    fn mainland(z: &[f64]) -> Vec<bool> {
        let mut body = vec![usize::MAX; COLS * ROWS];
        let mut best = (0, usize::MAX);
        for start in 0..COLS * ROWS {
            if z[start] < 1. || body[start] != usize::MAX {
                continue;
            }
            let mut stack = vec![start];
            body[start] = start;
            let mut size = 0;
            while let Some(i) = stack.pop() {
                size += 1;
                for d in MOVES.iter().take(8) {
                    let Some(n) = Self::offset((i % COLS, i / COLS), d.0, d.1) else {
                        continue;
                    };
                    if z[idx(n)] >= 1. && body[idx(n)] == usize::MAX {
                        body[idx(n)] = start;
                        stack.push(idx(n));
                    }
                }
            }
            if size > best.0 {
                best = (size, start);
            }
        }
        body.iter().map(|&b| b == best.1).collect()
    }
    fn at(&self, c: Cell) -> f64 {
        self.z[idx(c)]
    }
    fn land(&self, c: Cell) -> bool {
        self.main[idx(c)] && !self.lake[idx(c)]
    }
    fn offset(c: Cell, dx: i32, dy: i32) -> Option<Cell> {
        let x = c.0 as i32 + dx;
        let y = c.1 as i32 + dy;
        ((0..COLS as i32).contains(&x) && (0..ROWS as i32).contains(&y))
            .then(|| (x as usize, y as usize))
    }
    /// Ground slope at a cell as (dz/dx, dz/dy), from its land neighbours.
    fn gradient(&self, c: Cell) -> (f64, f64) {
        let at = |dx, dy| Self::offset(c, dx, dy).filter(|n| self.land(*n));
        let along = |a: Option<Cell>, b: Option<Cell>| match (a, b) {
            (Some(a), Some(b)) => (self.at(b) - self.at(a)) / (2. * CELL),
            (Some(a), None) => (self.at(c) - self.at(a)) / CELL,
            (None, Some(b)) => (self.at(b) - self.at(c)) / CELL,
            _ => 0.,
        };
        (along(at(-1, 0), at(1, 0)), along(at(0, -1), at(0, 1)))
    }
    /// Bridges from a cell in one of the eight directions: the first solid
    /// ground across a gap of water of at most `class.span()` cells, if its
    /// abutments are level enough for the deck. Each is a cell and a price.
    fn bridge(&self, a: Cell, d: (i32, i32), class: Class) -> Option<(Cell, f64)> {
        let mut deep = 0.;
        for n in 1..=i32::from(class.span()) + 1 {
            let t = Self::offset(a, d.0 * n, d.1 * n)?;
            if self.lake[idx(t)] {
                return None;
            }
            if !self.land(t) {
                deep += (-self.at(t)).clamp(0., 60.) / 15.;
                continue;
            }
            // Only a gap, not a step to the next cell.
            if n < 2 {
                return None;
            }
            let run = CELL * f64::from(d.0 * d.0 + d.1 * d.1).sqrt() * f64::from(n);
            if (self.at(t) - self.at(a)).abs() / run > class.grade() {
                return None;
            }
            return Some((t, run * BRIDGE_COST + CELL * deep));
        }
        None
    }
    /// Price in equivalent metres of one move over ground, or `None` if the
    /// move is not allowed.
    fn step(&self, a: Cell, b: Cell, d: (i32, i32), class: Class) -> Option<f64> {
        if !self.land(b) {
            return None;
        }
        let run = CELL * f64::from(d.0 * d.0 + d.1 * d.1).sqrt();
        let knight = d.0.abs() + d.1.abs() == 3;
        let (za, zb) = (self.at(a), self.at(b));
        let wet = if zb < 6. { 0.4 } else { 0. };
        if knight {
            // A knight move passes between two cells; both must be land and
            // the ground between must not hide a cliff or a gully.
            let (sx, sy) = (d.0.signum(), d.1.signum());
            let mids = if d.0.abs() == 2 {
                [(sx, 0), (sx, sy)]
            } else {
                [(0, sy), (sx, sy)]
            };
            for (mx, my) in mids {
                let m = Self::offset(a, mx, my)?;
                if !self.land(m) || (self.at(m) - (za + zb) / 2.).abs() > run * class.grade() * 0.6 {
                    return None;
                }
            }
        }
        let grade = (zb - za).abs() / run;
        if grade > class.grade() {
            return None;
        }
        // Gentle ground is nearly free; grades are charged quadratically. A
        // slope across the line of travel needs a terrace cut into the hill.
        let (gx, gy) = self.gradient(a);
        let (ux, uy) = (f64::from(d.0) * CELL / run, f64::from(d.1) * CELL / run);
        let across = (-gx * uy + gy * ux).abs();
        let price = 1. + (grade / 0.06).powi(2) + (across / 0.2).powi(2) + wet;
        Some(run * price)
    }
}

struct Search {
    cost: Vec<f64>,
    prev: Vec<u32>,
}

impl Search {
    fn price(&self, c: Cell) -> Option<f64> {
        let p = self.cost[idx(c)];
        p.is_finite().then_some(p)
    }
    fn trace(&self, c: Cell) -> Vec<Cell> {
        let mut at = idx(c) as u32;
        let mut path = vec![];
        while at != NONE {
            let i = at as usize;
            path.push((i % COLS, i / COLS));
            at = self.prev[i];
        }
        path.reverse();
        path
    }
}

struct Edge {
    to: u32,
    price: f64,
    bridge: bool,
}

/// Survey each possible move once per class. Building a route changes only
/// the reuse discount on land, never the slope, water depth or bridge price.
struct Moves {
    starts: Vec<usize>,
    edges: Vec<Edge>,
}

impl Moves {
    fn new(field: &Field, class: Class) -> Self {
        let mut starts = Vec::with_capacity(COLS * ROWS + 1);
        let mut edges = Vec::new();
        for i in 0..COLS * ROWS {
            starts.push(edges.len());
            let at = (i % COLS, i / COLS);
            if !field.land(at) {
                continue;
            }
            // Preserve search tie order: ordinary moves before bridges.
            for d in MOVES {
                if let Some(next) = Field::offset(at, d.0, d.1)
                    && let Some(price) = field.step(at, next, d, class)
                {
                    edges.push(Edge { to: idx(next) as u32, price, bridge: false });
                }
            }
            for &d in &MOVES[..8] {
                if let Some((next, price)) = field.bridge(at, d, class) {
                    edges.push(Edge { to: idx(next) as u32, price, bridge: true });
                }
            }
        }
        starts.push(edges.len());
        Self { starts, edges }
    }
}

/// Multi-source least-cost search over the lattice.
fn search(field: &Field, sources: &[Cell], moves: &Moves) -> Search {
    let mut s = Search {
        cost: vec![f64::INFINITY; COLS * ROWS],
        prev: vec![NONE; COLS * ROWS],
    };
    // Heap keys are integer millimetres so ordering is exact and deterministic.
    let mut heap = BinaryHeap::new();
    for &c in sources {
        s.cost[idx(c)] = 0.;
        heap.push(Reverse((0u64, idx(c) as u32)));
    }
    while let Some(Reverse((k, st))) = heap.pop() {
        let st = st as usize;
        if k as f64 / 1000. > s.cost[st] + 1e-6 {
            continue;
        }
        for edge in &moves.edges[moves.starts[st]..moves.starts[st + 1]] {
            let ns = edge.to as usize;
            let step = if !edge.bridge && field.road[ns] {
                edge.price * REUSE
            } else {
                edge.price
            };
            let total = s.cost[st] + step;
            if total < s.cost[ns] - 1e-9 {
                s.cost[ns] = total;
                s.prev[ns] = st as u32;
                heap.push(Reverse(((total * 1000.) as u64, ns as u32)));
            }
        }
    }
    s
}

/// The closest ground a road can actually reach to a place, within 2.4 km.
fn nearest_land(field: &Field, p: [f64; 2], reach: &Search) -> Option<Cell> {
    nearest(p, |c| field.land(c) && reach.price(c).is_some())
}

/// The closest lattice cell to a place that passes `fits`, within 2.4 km.
fn nearest(p: [f64; 2], fits: impl Fn(Cell) -> bool) -> Option<Cell> {
    let home = cell_of(p)?;
    (0..12i32)
        .flat_map(|r| {
            (-r..=r).flat_map(move |dy| {
                (-r..=r)
                    .filter(move |dx| dx.abs().max(dy.abs()) == r)
                    .map(move |dx| (dx, dy))
            })
        })
        .filter_map(|(dx, dy)| Field::offset(home, dx, dy))
        .find(|c| fits(*c))
}

/// How hard a journey is on a finished road: distance plus a penalty for grade.
/// Bridges are level, so they cost their length.
fn effort(a: [f64; 3], b: [f64; 3], deck: bool) -> f64 {
    let run = (a[0] - b[0]).hypot(a[1] - b[1]);
    if deck || run == 0. {
        return run;
    }
    run * (1. + ((b[2] - a[2]).abs() / run / 0.1).powi(2))
}

/// Value of a link to the people who would use it: towns trade, shrines are visited.
fn demand(a: Kind, b: Kind) -> f64 {
    match (a, b) {
        (Kind::Settlement, Kind::Settlement) => 4.,
        (Kind::Landmark, Kind::Landmark) => 0.5,
        _ => 1.,
    }
}

impl RoadNetwork {
    /// `places` are the settlements and landmarks to join, settlements first.
    /// `drainage` supplies the lakes the roads must go round.
    pub fn new(seed: u64, places: &[(String, Kind, [f64; 2])], drainage: &Drainage, ground: &Ground) -> Self {
        let mut field = Field::new(seed, drainage);
        let mut net = Self::default();
        let mut cells: Vec<Option<Cell>> = vec![];
        // A summit or a cove under a cliff may be out of reach of any road, so
        // sites snap to the nearest ground that can be reached from the first
        // settlement at the grade their class of road allows.
        let home = places
            .iter()
            .find(|p| p.1 == Kind::Settlement)
            .and_then(|p| nearest(p.2, |c| field.land(c)));
        let roads = Moves::new(&field, Class::Road);
        let tracks = Moves::new(&field, Class::Track);
        let by_road = search(&field, home.as_slice(), &roads);
        let by_track = search(&field, home.as_slice(), &tracks);
        for (name, kind, at) in places {
            let cell = nearest_land(
                &field,
                *at,
                if *kind == Kind::Settlement {
                    &by_road
                } else {
                    &by_track
                },
            );
            net.sites.push(Site {
                name: name.clone(),
                kind: *kind,
                at: *at,
                reached: cell.map(|c| {
                    let [x, y] = centre(c);
                    [x, y, field.at(c)]
                }),
            });
            cells.push(cell);
        }
        let mut joined = vec![false; places.len()];
        let first = places
            .iter()
            .position(|p| p.1 == Kind::Settlement)
            .filter(|i| cells[*i].is_some());
        let Some(first) = first else {
            return net;
        };
        field.road[idx(cells[first].unwrap())] = true;
        joined[first] = true;
        // Join in order of how cheaply each site reaches the network, so the
        // trunk forms between settlements before spurs hang off it.
        for (pass, class, moves) in [
            (Kind::Settlement, Class::Road, &roads),
            (Kind::Landmark, Class::Track, &tracks),
        ] {
            loop {
                let sources: Vec<Cell> = (0..COLS * ROWS)
                    .filter(|&i| field.road[i])
                    .map(|i| (i % COLS, i / COLS))
                    .collect();
                let found = search(&field, &sources, moves);
                let next = (0..places.len())
                    .filter(|&i| !joined[i] && places[i].1 == pass)
                    .filter_map(|i| Some((found.price(cells[i]?)?, i, cells[i]?)))
                    .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                let Some((_, i, c)) = next else { break };
                net.add(&mut field, class, &found.trace(c));
                joined[i] = true;
            }
        }
        net.shortcuts(&mut field, places, &cells, &roads);
        for p in net.sites.iter_mut().filter_map(|s| s.reached.as_mut()) {
            p[2] = ground.height(p[0], p[1]).max(0.);
        }
        net.relax(&field, ground);
        net
    }

    /// Name of a lattice point: the site standing on it or a numbered junction.
    fn label(&self, c: Cell) -> String {
        let [x, y] = centre(c);
        self.sites
            .iter()
            .find(|s| s.reached.is_some_and(|r| r[0] == x && r[1] == y))
            .map_or_else(
                || format!("junction {:.1},{:.1} km", x / 1000., y / 1000.),
                |s| s.name.clone(),
            )
    }

    /// Lay a path as routes. Stretches that already carry road are not built
    /// twice: only the new runs between network points become routes.
    fn add(&mut self, field: &mut Field, class: Class, path: &[Cell]) {
        // A bridge is one straight hop; put the cells it spans back in.
        let mut full: Vec<Cell> = vec![];
        for &c in path {
            if let Some(&p) = full.last() {
                let (dx, dy) = (c.0 as i32 - p.0 as i32, c.1 as i32 - p.1 as i32);
                let n = dx.abs().max(dy.abs());
                if n > 1 && (dx == 0 || dy == 0 || dx.abs() == dy.abs()) {
                    for k in 1..n {
                        full.push(Field::offset(p, dx / n * k, dy / n * k).unwrap());
                    }
                }
            }
            full.push(c);
        }
        let path = &full[..];
        let on: Vec<bool> = path.iter().map(|c| field.road[idx(*c)]).collect();
        let mut start = 0;
        for i in 1..path.len() {
            if !(on[i] || i == path.len() - 1) {
                continue;
            }
            if !(on[start] && on[i] && i - start == 1) {
                self.lay(field, class, &path[start..=i]);
            }
            start = i;
        }
        for c in path {
            if field.land(*c) {
                field.road[idx(*c)] = true;
            }
        }
    }

    fn lay(&mut self, field: &Field, class: Class, path: &[Cell]) {
        if path.len() < 2 {
            return;
        }
        let mut points: Vec<[f64; 3]> = path
            .iter()
            .map(|&c| {
                let [x, y] = centre(c);
                [x, y, field.at(c)]
            })
            .collect();
        // Bridges: lift the decks to a straight line between the abutments.
        let mut bridges = vec![];
        let mut i = 1;
        while i + 1 < path.len() {
            if field.land(path[i]) {
                i += 1;
                continue;
            }
            let end = (i..path.len())
                .find(|&k| field.land(path[k]))
                .unwrap_or(path.len() - 1);
            let (a, b) = (i - 1, end);
            for k in i..end {
                let t = (k - a) as f64 / (b - a) as f64;
                points[k][2] = points[a][2] + (points[b][2] - points[a][2]) * t;
            }
            bridges.push((a, b));
            i = end + 1;
        }
        let mut route = Route {
            class,
            from: self.label(path[0]),
            to: self.label(path[path.len() - 1]),
            points,
            length_m: 0.,
            ascent_m: 0.,
            max_grade: 0.,
            bridges,
            bridge_m: 0.,
        };
        route.measure();
        self.routes.push(route);
    }

    /// Effort to travel from a lattice point to each other point on the network.
    fn network_effort(&self, a: Cell) -> BTreeMap<Cell, f64> {
        let mut graph: BTreeMap<Cell, Vec<(Cell, f64)>> = BTreeMap::new();
        for r in &self.routes {
            let cs: Vec<Cell> = r
                .points
                .iter()
                .map(|p| cell_of([p[0], p[1]]).unwrap())
                .collect();
            for (k, w) in cs.windows(2).enumerate() {
                let d = effort(r.points[k], r.points[k + 1], r.deck(k));
                graph.entry(w[0]).or_default().push((w[1], d));
                graph.entry(w[1]).or_default().push((w[0], d));
            }
        }
        let mut dist: BTreeMap<Cell, f64> = BTreeMap::from([(a, 0.)]);
        let mut heap = BinaryHeap::from([Reverse((0u64, a))]);
        while let Some(Reverse((d, at))) = heap.pop() {
            if d as f64 / 1000. > dist[&at] + 1e-6 {
                continue;
            }
            for &(n, w) in graph.get(&at).into_iter().flatten() {
                let total = dist[&at] + w;
                if dist.get(&n).is_none_or(|old| total < *old) {
                    dist.insert(n, total);
                    heap.push(Reverse(((total * 1000.) as u64, n)));
                }
            }
        }
        dist
    }

    /// Where the road network forces a long detour between two sites, build the
    /// direct link if it is much shorter and enough people would use it. Links
    /// run along existing road where that is cheaper, so only new ground is
    /// built. This is how loops appear.
    fn shortcuts(
        &mut self,
        field: &mut Field,
        places: &[(String, Kind, [f64; 2])],
        cells: &[Option<Cell>],
        roads: &Moves,
    ) {
        let ids: Vec<usize> = (0..places.len()).filter(|&i| cells[i].is_some()).collect();
        for _ in 0..4 {
            let mut best: Option<(f64, Vec<Cell>)> = None;
            for (n, &i) in ids.iter().enumerate() {
                let a = cells[i].unwrap();
                let travel = self.network_effort(a);
                let mut found: Option<Search> = None;
                for &j in &ids[n + 1..] {
                    let b = cells[j].unwrap();
                    let Some(&around) = travel.get(&b) else {
                        continue;
                    };
                    let direct = (centre(a)[0] - centre(b)[0]).hypot(centre(a)[1] - centre(b)[1]);
                    // Only plausible if the network path is a clear detour and
                    // the link itself is not long.
                    if around < 1.4 * direct || direct > 14000. {
                        continue;
                    }
                    let s = found.get_or_insert_with(|| search(field, &[a], roads));
                    let Some(price) = s.price(b) else { continue };
                    let path = s.trace(b);
                    let new: f64 = path
                        .windows(2)
                        .map(|w| {
                            let p = |c: Cell| {
                                let [x, y] = centre(c);
                                [x, y, field.at(c).max(0.)]
                            };
                            let deck = !field.land(w[0]) || !field.land(w[1]);
                            effort(p(w[0]), p(w[1]), deck)
                        })
                        .sum();
                    if new >= 0.7 * around {
                        continue;
                    }
                    let value = (around - new) * demand(places[i].1, places[j].1);
                    if value > 0.5 * price && best.as_ref().is_none_or(|x| value > x.0) {
                        best = Some((value, path));
                    }
                }
            }
            let Some((_, path)) = best else { break };
            self.add(field, Class::Shortcut, &path);
        }
    }

    /// Relax the lattice's zig-zags into curves. A point only moves if the road
    /// stays on land within its grade; sites, junctions and bridges stay put.
    fn relax(&mut self, field: &Field, ground: &Ground) {
        let mut fixed: BTreeSet<(i64, i64)> = self
            .sites
            .iter()
            .filter_map(|s| s.reached.as_ref().map(key))
            .collect();
        for r in &self.routes {
            fixed.insert(key(&r.points[0]));
            fixed.insert(key(r.points.last().unwrap()));
        }
        let land = |x: f64, y: f64| relief(field.seed, x, y) >= 1.;
        self.routes.par_iter_mut().for_each(|r| {
            let limit = r.class.grade();
            let mut pinned: Vec<bool> = r.points.iter().map(|p| fixed.contains(&key(p))).collect();
            for &(a, b) in &r.bridges {
                pinned[a..=b].fill(true);
            }
            let dry = |u: &[f64; 3], v: &[f64; 3]| land((u[0] + v[0]) / 2., (u[1] + v[1]) / 2.);
            let steep = |u: &[f64; 3], v: &[f64; 3]| {
                let run = (u[0] - v[0]).hypot(u[1] - v[1]).max(1.);
                (u[2] - v[2]).abs() / run > limit
            };
            // The last passes round off what the grade limit left angular: a
            // builder eases a corner with a little cut and fill. Water still
            // holds the line, and this is the curve that is drawn and walked.
            for pass in 0..11 {
                let graded = pass < 8;
                for k in 1..r.points.len() - 1 {
                    if pinned[k] {
                        continue;
                    }
                    let (a, p, b) = (r.points[k - 1], r.points[k], r.points[k + 1]);
                    let (x, y) = (
                        0.5 * p[0] + 0.25 * (a[0] + b[0]),
                        0.5 * p[1] + 0.25 * (a[1] + b[1]),
                    );
                    let q = [x, y, relief(field.seed, x, y)];
                    if q[2] >= 1.
                        && dry(&a, &q)
                        && dry(&q, &b)
                        && !(graded && (steep(&a, &q) || steep(&q, &b)))
                        && !field.lakes.between(&a, &q)
                        && !field.lakes.between(&q, &b)
                    {
                        r.points[k] = q;
                    }
                }
            }
            r.survey(field, ground, &pinned);
            r.measure();
        });
    }

    /// Shortest way along the built roads between two named sites, as metres
    /// of road and metres climbed. Routes join wherever they share a point, so
    /// a junction in the middle of another route connects like any other.
    pub fn distance(&self, from: &str, to: &str) -> Option<(f64, f64)> {
        self.path(from, to).map(|(m, up, _)| (m, up))
    }

    /// The same shortest way as `distance`, plus the polyline walked, in
    /// island metres from the first site's road end to the second's.
    pub fn path(&self, from: &str, to: &str) -> Option<(f64, f64, Vec<[f64; 3]>)> {
        let goal = self.road_end(to)?;
        self.search_from(from, Some(goal))?.trace(goal)
    }

    fn road_end(&self, name: &str) -> Option<RoadEnd> {
        let site = self.sites.iter().find(|s| s.name == name)?;
        site.reached.as_ref().map(key)
    }

    /// A single trip can stop at its destination. When placing outposts,
    /// finish the search once per town and reuse it for every landmark.
    pub(crate) fn paths_from(&self, from: &str) -> Option<RoadPaths<'_>> {
        self.search_from(from, None)
    }

    fn search_from(&self, from: &str, goal: Option<RoadEnd>) -> Option<RoadPaths<'_>> {
        let start = self.road_end(from)?;
        let mut edges: BTreeMap<RoadEnd, Vec<(RoadEnd, f64, f64)>> = BTreeMap::new();
        let mut at_key = BTreeMap::new();
        for r in &self.routes {
            for w in r.points.windows(2) {
                let (a, b) = (key(&w[0]), key(&w[1]));
                at_key.insert(a, w[0]);
                at_key.insert(b, w[1]);
                let m = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
                let up = (w[1][2] - w[0][2]).max(0.);
                let down = (w[0][2] - w[1][2]).max(0.);
                edges.entry(a).or_default().push((b, m, up));
                edges.entry(b).or_default().push((a, m, down));
            }
        }
        let mut best = BTreeMap::from([(start, (0., 0.))]);
        let mut before = BTreeMap::new();
        let mut open = BinaryHeap::from([(Reverse((0.0f64).to_bits()), start)]);
        while let Some((Reverse(bits), here)) = open.pop() {
            let (m, up) = best[&here];
            if f64::from_bits(bits) > m {
                continue;
            }
            if Some(here) == goal {
                break;
            }
            for &(next, dm, dup) in edges.get(&here).into_iter().flatten() {
                let cost = (m + dm, up + dup);
                if best.get(&next).is_none_or(|b| cost.0 < b.0) {
                    best.insert(next, cost);
                    before.insert(next, here);
                    open.push((Reverse(cost.0.to_bits()), next));
                }
            }
        }
        Some(RoadPaths { network: self, best, before, at_key })
    }

    pub fn total_km(&self) -> f64 {
        self.routes.iter().map(|r| r.length_m).sum::<f64>() / 1000.
    }
    pub fn bridge_count(&self) -> usize {
        self.routes.iter().map(|r| r.bridges.len()).sum()
    }
    /// Sites no road touches, though some other site could be reached.
    pub fn unreached(&self) -> Vec<&Site> {
        let touched: BTreeSet<(i64, i64)> = self
            .routes
            .iter()
            .flat_map(|r| r.points.iter().map(key))
            .collect();
        let reachable = self.sites.iter().filter(|o| o.reached.is_some()).count();
        self.sites
            .iter()
            .filter(|s| match &s.reached {
                Some(r) => !touched.contains(&key(r)) && reachable > 1,
                None => true,
            })
            .collect()
    }
}

type RoadEnd = (i64, i64);

pub(crate) struct RoadPaths<'a> {
    network: &'a RoadNetwork,
    best: BTreeMap<RoadEnd, (f64, f64)>,
    before: BTreeMap<RoadEnd, RoadEnd>,
    at_key: BTreeMap<RoadEnd, [f64; 3]>,
}

impl RoadPaths<'_> {
    pub(crate) fn path_to(&self, name: &str) -> Option<(f64, f64, Vec<[f64; 3]>)> {
        self.trace(self.network.road_end(name)?)
    }

    fn trace(&self, goal: RoadEnd) -> Option<(f64, f64, Vec<[f64; 3]>)> {
        let &(m, up) = self.best.get(&goal)?;
        let mut points = vec![*self.at_key.get(&goal)?];
        let mut k = goal;
        while let Some(&prev) = self.before.get(&k) {
            points.push(self.at_key[&prev]);
            k = prev;
        }
        points.reverse();
        Some((m, up, points))
    }
}

impl Route {
    /// Is the segment starting at point `k` part of a bridge?
    fn deck(&self, k: usize) -> bool {
        self.bridges.iter().any(|&(a, b)| a <= k && k < b)
    }

    fn measure(&mut self) {
        let (mut length_m, mut ascent_m, mut max_grade, mut bridge_m) = (0., 0., 0f64, 0.);
        for (k, w) in self.points.windows(2).enumerate() {
            let run = (w[0][0] - w[1][0]).hypot(w[0][1] - w[1][1]);
            let rise = w[1][2] - w[0][2];
            length_m += run;
            if self.deck(k) {
                bridge_m += run;
            } else {
                ascent_m += rise.max(0.);
                max_grade = max_grade.max(rise.abs() / run);
            }
        }
        self.length_m = length_m;
        self.ascent_m = ascent_m;
        self.max_grade = max_grade;
        self.bridge_m = bridge_m;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geography::Drainage;

    /// Metres of line lying in open inland water.
    fn wet_metres(line: &[[f64; 3]], d: &Drainage) -> f64 {
        let mut wet = 0.;
        for w in line.windows(2) {
            let run = (w[0][0] - w[1][0]).hypot(w[0][1] - w[1][1]);
            let n = (run / 10.).ceil().max(1.) as usize;
            for s in 0..n {
                let t = (s as f64 + 0.5) / n as f64;
                let (x, y) = (
                    w[0][0] + (w[1][0] - w[0][0]) * t,
                    w[0][1] + (w[1][1] - w[0][1]) * t,
                );
                if d.pools().any(|p| p.has_vertex(x, y)) {
                    wet += run / n as f64;
                }
            }
        }
        wet
    }

    /// Roads used to be planned against the sea alone, so kilometres of them
    /// ran along lake beds. The planned line is the one drawn and walked: it
    /// may not touch a lake, and going round must not cut a site off.
    #[test]
    fn roads_go_round_lakes() {
        let data = crate::Content::parse(crate::layout::village_toml()).unwrap();
        for seed in [4, 42] {
            let d = Drainage::new(seed, &data);
            assert!(d.pools().count() > 20, "seed {seed} has lakes to avoid");
            let net = RoadNetwork::new(seed, &data.road_sites(), &d, &Ground::survey(seed, &data));
            for r in &net.routes {
                let wet = wet_metres(&r.points, &d);
                assert!(
                    wet == 0.,
                    "seed {seed}: {wet:.0} m of {} -> {} is in a lake",
                    r.from,
                    r.to
                );
            }
            assert!(net.unreached().len() <= 1, "seed {seed}: {:?}", net.unreached());
        }
    }

    #[test]
    #[ignore]
    fn survey_lakes() {
        let data = crate::Content::parse(crate::layout::village_toml()).unwrap();
        for seed in [1, 2, 3, 4, 5, 7, 42] {
            let d = Drainage::new(seed, &data);
            let net = RoadNetwork::new(seed, &data.road_sites(), &d, &Ground::survey(seed, &data));
            println!(
                "seed {seed}: pools {} km {:.1} bridges {} unreached {}",
                d.pools().count(),
                net.total_km(),
                net.bridge_count(),
                net.unreached().len(),
            );
            for r in &net.routes {
                let wet = wet_metres(&r.points, &d);
                if wet > 0. {
                    println!("   {wet:5.0} m in a lake: {} -> {}", r.from, r.to);
                }
            }
            // Lakes with a road close by: places to look at in a render.
            for p in d.pools().filter(|p| p.wet_vertices().count() > 120) {
                let near = net
                    .routes
                    .iter()
                    .flat_map(|r| r.points.iter())
                    .map(|q| (q[0] - p.centre.0).hypot(q[1] - p.centre.1))
                    .fold(f64::INFINITY, f64::min);
                if near < 500. {
                    println!(
                        "   lake at {:.0},{:.0}: {} vertices, road {near:.0} m from its deepest point",
                        p.centre.0,
                        p.centre.1,
                        p.wet_vertices().count()
                    );
                }
            }
        }
    }
}
