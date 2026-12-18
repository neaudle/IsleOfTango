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
//! road cuts across an inlet instead of going all the way round it.
//!
//! Settlements are joined first, every reachable landmark then branches off the
//! cheapest point of the existing network, and a detour check adds shortcuts
//! where the network makes travellers go the long way round, weighted by how
//! many people would use the link. Finally the lattice's zig-zags are relaxed
//! into curves wherever that keeps the road on land within its grade. The
//! result is derived state, rebuilt identically on restore, so it adds nothing
//! to a save and changes no resident's behaviour.
use super::relief;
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

struct Field {
    seed: u64,
    z: Vec<f64>,
    /// Ground on the main island: only this can carry a road. Skerries and
    /// stacks offshore are land too, but a road cannot be built up from them.
    main: Vec<bool>,
    /// Cells already carrying road.
    road: Vec<bool>,
}

#[derive(Clone, Copy)]
struct Plan {
    grade: f64,
    span: u8,
}

impl Field {
    fn new(seed: u64) -> Self {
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
        self.main[idx(c)]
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
    /// ground across a gap of water of at most `plan.span` cells, if its
    /// abutments are level enough for the deck. Each is a cell and a price.
    fn bridge(&self, a: Cell, d: (i32, i32), plan: Plan) -> Option<(Cell, f64)> {
        let mut deep = 0.;
        for n in 1..=i32::from(plan.span) + 1 {
            let t = Self::offset(a, d.0 * n, d.1 * n)?;
            if !self.land(t) {
                deep += (-self.at(t)).clamp(0., 60.) / 15.;
                continue;
            }
            // Only a gap, not a step to the next cell.
            if n < 2 {
                return None;
            }
            let run = CELL * f64::from(d.0 * d.0 + d.1 * d.1).sqrt() * f64::from(n);
            if (self.at(t) - self.at(a)).abs() / run > plan.grade {
                return None;
            }
            return Some((t, run * BRIDGE_COST + CELL * deep));
        }
        None
    }
    /// Price in equivalent metres of one move over ground, or `None` if the
    /// move is not allowed.
    fn step(&self, a: Cell, b: Cell, d: (i32, i32), plan: Plan) -> Option<f64> {
        if !self.land(b) {
            return None;
        }
        let run = CELL * f64::from(d.0 * d.0 + d.1 * d.1).sqrt();
        let knight = d.0.abs() + d.1.abs() == 3;
        let (za, zb) = (self.at(a), self.at(b));
        let wet = if zb < 6. { 0.4 } else { 0. };
        let reuse = if self.road[idx(b)] { REUSE } else { 1. };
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
                if !self.land(m) || (self.at(m) - (za + zb) / 2.).abs() > run * plan.grade * 0.6 {
                    return None;
                }
            }
        }
        let grade = (zb - za).abs() / run;
        if grade > plan.grade {
            return None;
        }
        // Gentle ground is nearly free; grades are charged quadratically. A
        // slope across the line of travel needs a terrace cut into the hill.
        let (gx, gy) = self.gradient(a);
        let (ux, uy) = (f64::from(d.0) * CELL / run, f64::from(d.1) * CELL / run);
        let across = (-gx * uy + gy * ux).abs();
        let price = 1. + (grade / 0.06).powi(2) + (across / 0.2).powi(2) + wet;
        Some(run * price * reuse)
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

/// Multi-source least-cost search over the lattice.
fn search(field: &Field, sources: &[Cell], plan: Plan) -> Search {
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
        let at = (st % COLS, st / COLS);
        let bridges = MOVES
            .iter()
            .take(8)
            .filter_map(|&d| field.bridge(at, d, plan));
        let steps = MOVES.iter().filter_map(|&d| {
            let next = Field::offset(at, d.0, d.1)?;
            Some((next, field.step(at, next, d, plan)?))
        });
        for (next, step) in steps.chain(bridges).collect::<Vec<_>>() {
            let total = s.cost[st] + step;
            let ns = idx(next);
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
        .find(|c| field.land(*c) && reach.price(*c).is_some())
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
    pub fn new(seed: u64, places: &[(String, Kind, [f64; 2])]) -> Self {
        let mut field = Field::new(seed);
        let mut net = Self::default();
        let mut cells: Vec<Option<Cell>> = vec![];
        // A summit or a cove under a cliff may be out of reach of any road, so
        // sites snap to the nearest ground that can be reached from the first
        // settlement at the grade their class of road allows.
        let home = places
            .iter()
            .find(|p| p.1 == Kind::Settlement)
            .and_then(|p| cell_of(p.2))
            .filter(|c| field.land(*c));
        let reach = |class: Class| {
            let plan = Plan {
                grade: class.grade(),
                span: class.span(),
            };
            search(&field, home.as_slice(), plan)
        };
        let (by_road, by_track) = (reach(Class::Road), reach(Class::Track));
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
        for pass in [Kind::Settlement, Kind::Landmark] {
            let class = if pass == Kind::Settlement {
                Class::Road
            } else {
                Class::Track
            };
            let plan = Plan {
                grade: class.grade(),
                span: class.span(),
            };
            loop {
                let sources: Vec<Cell> = (0..COLS * ROWS)
                    .filter(|&i| field.road[i])
                    .map(|i| (i % COLS, i / COLS))
                    .collect();
                let found = search(&field, &sources, plan);
                let next = (0..places.len())
                    .filter(|&i| !joined[i] && places[i].1 == pass)
                    .filter_map(|i| Some((found.price(cells[i]?)?, i, cells[i]?)))
                    .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                let Some((_, i, c)) = next else { break };
                net.add(&mut field, class, &found.trace(c));
                joined[i] = true;
            }
        }
        net.shortcuts(&mut field, places, &cells);
        net.relax(&field);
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
    ) {
        let ids: Vec<usize> = (0..places.len()).filter(|&i| cells[i].is_some()).collect();
        let plan = Plan {
            grade: ROAD_GRADE,
            span: ROAD_SPAN,
        };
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
                    let s = found.get_or_insert_with(|| search(field, &[a], plan));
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
    fn relax(&mut self, field: &Field) {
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
        for r in &mut self.routes {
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
            for _ in 0..8 {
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
                    if q[2] >= 1. && dry(&a, &q) && dry(&q, &b) && !steep(&a, &q) && !steep(&q, &b)
                    {
                        r.points[k] = q;
                    }
                }
            }
            r.measure();
        }
    }

    /// Shortest way along the built roads between two named sites, as metres
    /// of road and metres climbed. Routes join wherever they share a point, so
    /// a junction in the middle of another route connects like any other.
    pub fn distance(&self, from: &str, to: &str) -> Option<(f64, f64)> {
        let at = |n: &str| self.sites.iter().find(|s| s.name == n)?.reached;
        let (start, goal) = (key(&at(from)?), key(&at(to)?));
        let mut edges: BTreeMap<(i64, i64), Vec<((i64, i64), f64, f64)>> = BTreeMap::new();
        for r in &self.routes {
            for w in r.points.windows(2) {
                let (a, b) = (key(&w[0]), key(&w[1]));
                let m = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
                let up = (w[1][2] - w[0][2]).max(0.);
                let down = (w[0][2] - w[1][2]).max(0.);
                edges.entry(a).or_default().push((b, m, up));
                edges.entry(b).or_default().push((a, m, down));
            }
        }
        let mut best: BTreeMap<(i64, i64), (f64, f64)> = BTreeMap::from([(start, (0., 0.))]);
        let mut open = BinaryHeap::from([(Reverse((0.0f64).to_bits()), start)]);
        while let Some((Reverse(bits), here)) = open.pop() {
            let (m, up) = best[&here];
            if f64::from_bits(bits) > m {
                continue;
            }
            if here == goal {
                return Some((m, up));
            }
            for &(next, dm, dup) in edges.get(&here).into_iter().flatten() {
                let cost = (m + dm, up + dup);
                if best.get(&next).is_none_or(|b| cost.0 < b.0) {
                    best.insert(next, cost);
                    open.push((Reverse(cost.0.to_bits()), next));
                }
            }
        }
        None
    }
    /// The points of the same shortest way `distance` measures, from the
    /// road end at `from` to the road end at `to`. Read-only: it plans nothing.
    pub fn path(&self, from: &str, to: &str) -> Option<Vec<[f64; 3]>> {
        let at = |n: &str| self.sites.iter().find(|s| s.name == n)?.reached;
        let (start, goal) = (key(&at(from)?), key(&at(to)?));
        let mut edges: BTreeMap<(i64, i64), Vec<((i64, i64), f64)>> = BTreeMap::new();
        let mut point: BTreeMap<(i64, i64), [f64; 3]> = BTreeMap::new();
        for r in &self.routes {
            for w in r.points.windows(2) {
                let (a, b) = (key(&w[0]), key(&w[1]));
                let m = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
                point.entry(a).or_insert(w[0]);
                point.entry(b).or_insert(w[1]);
                edges.entry(a).or_default().push((b, m));
                edges.entry(b).or_default().push((a, m));
            }
        }
        let mut best: BTreeMap<(i64, i64), f64> = BTreeMap::from([(start, 0.)]);
        let mut prev: BTreeMap<(i64, i64), (i64, i64)> = BTreeMap::new();
        let mut open = BinaryHeap::from([(Reverse((0.0f64).to_bits()), start)]);
        while let Some((Reverse(bits), here)) = open.pop() {
            let m = best[&here];
            if f64::from_bits(bits) > m {
                continue;
            }
            if here == goal {
                let mut keys = vec![here];
                while let Some(&p) = prev.get(keys.last().unwrap()) {
                    keys.push(p);
                }
                keys.reverse();
                // A site on its own road end is a path of one point.
                return Some(if keys.len() == 1 {
                    vec![at(from)?]
                } else {
                    keys.iter().map(|k| point[k]).collect()
                });
            }
            for &(next, dm) in edges.get(&here).into_iter().flatten() {
                let cost = m + dm;
                if best.get(&next).is_none_or(|b| cost < *b) {
                    best.insert(next, cost);
                    prev.insert(next, here);
                    open.push((Reverse(cost.to_bits()), next));
                }
            }
        }
        None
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

    fn sim_net(seed: u64) -> RoadNetwork {
        let sim = crate::Sim::new(seed, crate::VILLAGE);
        (*sim.network).clone()
    }

    fn over_water(r: &Route, k: usize) -> bool {
        r.bridges.iter().any(|&(a, b)| a < k && k < b)
    }

    #[test]
    fn roads_join_the_settlements_and_stay_on_land_within_grade() {
        for seed in [5, 7, 42] {
            let net = sim_net(seed);
            let trunk = net
                .routes
                .iter()
                .find(|r| r.class == Class::Road)
                .expect("a road between the settlements");
            assert!(trunk.max_grade <= ROAD_GRADE + 1e-9);
            assert!(trunk.length_m > 18000., "{}", trunk.length_m);
            for r in &net.routes {
                assert!(
                    r.max_grade <= r.class.grade() + 1e-9,
                    "{:?} {} {}",
                    r.class,
                    r.to,
                    r.max_grade
                );
                // Only bridge decks are over water.
                for (k, p) in r.points.iter().enumerate() {
                    let wet = relief(seed, p[0], p[1]) < 1.;
                    assert!(
                        !wet || over_water(r, k),
                        "{} -> {} point {k} {p:?}",
                        r.from,
                        r.to
                    );
                }
            }
            // A site is either on the network or honestly reported as cut off.
            let cut: Vec<_> = net.unreached().iter().map(|s| s.name.clone()).collect();
            // On a rough seed a steep summit or a shoal's shore may stay cut
            // off, but most places are reached.
            assert!(cut.len() * 2 <= net.sites.len(), "seed {seed}: {cut:?}");
            assert!(net.sites.iter().take(2).all(|s| !cut.contains(&s.name)));
        }
    }

    #[test]
    fn bridges_are_short_and_roads_do_not_duplicate_each_other() {
        for seed in [5, 7, 42] {
            let net = sim_net(seed);
            let reach = (f64::from(ROAD_SPAN) + 1.) * CELL * 1.5;
            let mut seen = BTreeSet::new();
            for r in &net.routes {
                for &(a, b) in &r.bridges {
                    let span =
                        (r.points[a][0] - r.points[b][0]).hypot(r.points[a][1] - r.points[b][1]);
                    assert!(span <= reach, "{} -> {} bridge {span} m", r.from, r.to);
                    let rise = (r.points[a][2] - r.points[b][2]).abs();
                    assert!(
                        rise / span <= r.class.grade() + 1e-9,
                        "{} -> {} deck",
                        r.from,
                        r.to
                    );
                }
                // Interior points belong to one route; only junctions are shared.
                for p in &r.points[1..r.points.len() - 1] {
                    assert!(seen.insert(key(p)), "{} -> {} reuses a point", r.from, r.to);
                }
            }
        }
    }

    #[test]
    fn roads_curve_instead_of_zig_zagging() {
        let net = sim_net(42);
        let (mut turn, mut n) = (0., 0);
        for r in net.routes.iter().filter(|r| r.class == Class::Road) {
            for w in r.points.windows(3) {
                let a = (w[1][1] - w[0][1]).atan2(w[1][0] - w[0][0]);
                let b = (w[2][1] - w[1][1]).atan2(w[2][0] - w[1][0]);
                let d = (b - a + std::f64::consts::PI).rem_euclid(2. * std::f64::consts::PI)
                    - std::f64::consts::PI;
                turn += d.abs();
                n += 1;
            }
        }
        let mean = turn / f64::from(n);
        assert!(mean < 0.35, "mean turn {mean} rad");
    }

    #[test]
    fn the_network_is_deterministic_and_seed_dependent() {
        let a = sim_net(42);
        let b = sim_net(42);
        assert_eq!(a.routes.len(), b.routes.len());
        for (x, y) in a.routes.iter().zip(&b.routes) {
            assert_eq!(x.points, y.points);
        }
        let c = sim_net(7);
        assert!(
            a.routes
                .iter()
                .zip(&c.routes)
                .any(|(x, y)| x.points != y.points)
        );
    }

    #[test]
    fn every_route_starts_on_the_network_it_joins() {
        let net = sim_net(42);
        let mut on: Vec<[f64; 3]> = vec![];
        for r in &net.routes {
            if !on.is_empty() {
                assert!(
                    on.contains(&r.points[0]),
                    "{} -> {} floats free",
                    r.from,
                    r.to
                );
            }
            on.extend(&r.points);
        }
    }
}
