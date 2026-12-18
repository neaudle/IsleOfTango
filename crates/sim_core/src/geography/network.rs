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
use super::drainage::{CHANNEL_CELLS, Drainage, POOL_CM};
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
    /// A settlement entered on foot, such as a lighthouse: a trail reaches it.
    Station,
    Landmark,
}

impl Kind {
    /// Settlements are joined by service road, everything else by foot trail.
    fn class(self) -> Class {
        if self == Kind::Settlement {
            Class::Road
        } else {
            Class::Track
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Class {
    /// A service road joining settlements. Gentle grades, wide curves.
    Road,
    /// A foot trail to a landmark or station. Climbs harder, hugs the ground.
    Track,
    /// Built later because the network forced a long detour.
    Shortcut,
}

/// The design values of a class of way. They are game rules for a fictional
/// island, not a construction standard: what matters is that a trail and a
/// service road differ, and that both are checked the same way.
#[derive(Clone, Copy, Debug)]
pub struct Standard {
    /// Hard limit on the grade between lattice points.
    pub grade: f64,
    /// Grade at which the price of a step has doubled again: a soft preference
    /// for easy ground below the hard limit.
    pub knee: f64,
    /// Cross slope at which a bench cut costs as much as the distance itself.
    /// A road needs a wide cut and fill, a trail only a narrow tread.
    pub bench: f64,
    /// Price weight of crossing a surface channel: dearer for a road, which
    /// needs a culvert, than for a trail, which can ford a trickle.
    pub ford: f64,
    /// Price weight of flooded ground.
    pub bog: f64,
    /// Longest water gap bridged, in lattice cells.
    pub span: u8,
    /// Steepest rise over run across any 100 m, on the ground as walked.
    pub pitch: f64,
    /// Steepest rise over run across any 500 m.
    pub sustained: f64,
    /// Largest channel crossed, in drainage cells of catchment.
    pub max_channel_cells: u32,
    /// Most flooded ground on one way, in metres.
    pub max_pool_m: f64,
    /// Rounds of smoothing: a road is drawn to a gentler curve than a trail.
    pub smoothing: usize,
}

impl Class {
    pub fn standard(self) -> Standard {
        match self {
            Class::Track => Standard {
                grade: TRACK_GRADE,
                knee: 0.09,
                bench: 0.35,
                ford: 0.6,
                bog: 3.,
                span: TRACK_SPAN,
                pitch: TRACK_GRADE,
                sustained: 0.14,
                max_channel_cells: 300,
                max_pool_m: 600.,
                smoothing: 4,
            },
            Class::Road | Class::Shortcut => Standard {
                grade: ROAD_GRADE,
                knee: 0.06,
                bench: 0.2,
                ford: 1.2,
                bog: 4.,
                span: ROAD_SPAN,
                // Between lattice points the ground can be a little steeper
                // than the grade of the line drawn through them.
                pitch: ROAD_GRADE * 1.5,
                sustained: 0.1,
                max_channel_cells: 300,
                max_pool_m: 300.,
                smoothing: 12,
            },
        }
    }
    fn grade(self) -> f64 {
        self.standard().grade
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
    /// The same drainage the rest of the island uses, derived from the seed.
    drain: Drainage,
    /// Price of the wet ground in each cell, as a weight on a plain step:
    /// channel catchment and flooded depth, before a class scales them.
    channel: Vec<u32>,
    pool: Vec<i32>,
}

type Plan = Standard;

/// How much worse than dry ground is standing in a channel of this catchment.
fn channel_load(cells: u32) -> f64 {
    if cells == 0 {
        0.
    } else {
        (1. + f64::from(cells) / f64::from(CHANNEL_CELLS)).ln()
    }
}

/// How much worse than dry ground is flooded ground of this depth.
fn pool_load(cm: i32) -> f64 {
    if cm < POOL_CM {
        0.
    } else {
        1. + f64::from(cm.min(600)) / 300.
    }
}

impl Field {
    fn new(seed: u64) -> Self {
        let mut z = Vec::with_capacity(COLS * ROWS);
        let drain = Drainage::new(seed);
        let (mut channel, mut pool) = (vec![], vec![]);
        for y in 0..ROWS {
            for x in 0..COLS {
                let [px, py] = centre((x, y));
                z.push(relief(seed, px, py));
                channel.push(drain.channel_cells(px, py));
                pool.push(drain.pool_cm(px, py));
            }
        }
        let main = Self::mainland(&z);
        Self {
            seed,
            z,
            main,
            road: vec![false; COLS * ROWS],
            drain,
            channel,
            pool,
        }
    }
    /// Price weight of the wet ground at a point, for a class of way.
    fn load_at(&self, x: f64, y: f64, plan: Plan) -> f64 {
        plan.ford * channel_load(self.drain.channel_cells(x, y))
            + plan.bog * pool_load(self.drain.pool_cm(x, y))
    }
    /// Wet ground a straight chord passes over, in weighted metres. Water is
    /// not wet ground here: a deck has its own price.
    fn burden(&self, a: [f64; 3], b: [f64; 3], plan: Plan) -> f64 {
        let run = (a[0] - b[0]).hypot(a[1] - b[1]);
        let n = (run / 20.).ceil().max(1.) as usize;
        (0..n)
            .map(|k| {
                let t = (k as f64 + 0.5) / n as f64;
                let (x, y) = (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t);
                self.load_at(x, y, plan) * run / n as f64
            })
            .sum()
    }
    /// Is every 40 m of a straight chord on land?
    fn dry(&self, a: [f64; 3], b: [f64; 3]) -> bool {
        let run = (a[0] - b[0]).hypot(a[1] - b[1]);
        let n = ((run / 40.).ceil() as usize).max(1);
        (1..n).all(|k| {
            let t = k as f64 / n as f64;
            relief(
                self.seed,
                a[0] + (b[0] - a[0]) * t,
                a[1] + (b[1] - a[1]) * t,
            ) >= 1.
        })
    }
    /// Steepest rise over run across any 100 m of a straight chord, on the
    /// real relief rather than the lattice's.
    fn pitch(&self, a: [f64; 3], b: [f64; 3]) -> f64 {
        let run = (a[0] - b[0]).hypot(a[1] - b[1]).max(1.);
        let n = ((run / 100.).ceil() as usize).max(1);
        let h = |k: usize| {
            let t = k as f64 / n as f64;
            relief(self.seed, a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)
        };
        (0..n)
            .map(|k| (h(k + 1) - h(k)).abs() / (run / n as f64))
            .fold(0., f64::max)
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
        // Entering a channel or a pool is dearer the bigger the channel or the
        // deeper the pool, so a crossing finds the narrow point and a road
        // keeps out of bogs. Existing road is already built across them.
        let wetness = if self.road[idx(b)] {
            0.
        } else {
            plan.ford * channel_load(self.channel[idx(b)]) + plan.bog * pool_load(self.pool[idx(b)])
        };
        let price = 1. + (grade / plan.knee).powi(2) + (across / plan.bench).powi(2) + wet + wetness;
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
        (Kind::Station, Kind::Station) => 1.,
        (Kind::Settlement, Kind::Station) | (Kind::Station, Kind::Settlement) => 2.,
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
        let reach = |class: Class| search(&field, home.as_slice(), class.standard());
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
        for class in [Class::Road, Class::Track] {
            let plan = class.standard();
            loop {
                let sources: Vec<Cell> = (0..COLS * ROWS)
                    .filter(|&i| field.road[i])
                    .map(|i| (i % COLS, i / COLS))
                    .collect();
                let found = search(&field, &sources, plan);
                let next = (0..places.len())
                    .filter(|&i| !joined[i] && places[i].1.class() == class)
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
        let plan = Class::Shortcut.standard();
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
                    // A shortcut that would be too steep, or ford a big river
                    // or run through a bog, is not worth its saving.
                    let walked: Vec<[f64; 3]> = path
                        .iter()
                        .map(|&c| {
                            let [x, y] = centre(c);
                            [x, y, field.at(c)]
                        })
                        .collect();
                    if plan.admits(&audit(field.seed, &field.drain, &walked)).is_err() {
                        continue;
                    }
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
        for r in &mut self.routes {
            let plan = r.class.standard();
            let mut pinned: Vec<bool> = r.points.iter().map(|p| fixed.contains(&key(p))).collect();
            for &(a, b) in &r.bridges {
                pinned[a..=b].fill(true);
            }
            // What a chord costs to walk and build: its length, made dearer by
            // the steepest 100 m on the real relief and by the wet ground it
            // crosses. `None` if it leaves the land or exceeds the hard grade.
            let cost = |u: [f64; 3], v: [f64; 3]| -> Option<f64> {
                let run = (u[0] - v[0]).hypot(u[1] - v[1]).max(1.);
                if (u[2] - v[2]).abs() / run > plan.grade || !field.dry(u, v) {
                    return None;
                }
                let pitch = field.pitch(u, v);
                Some(run * (1. + (pitch / plan.knee).powi(2)) + field.burden(u, v, plan))
            };
            for _ in 0..plan.smoothing {
                for k in 1..r.points.len() - 1 {
                    if pinned[k] {
                        continue;
                    }
                    let (a, p, b) = (r.points[k - 1], r.points[k], r.points[k + 1]);
                    let here = cost(a, p)
                        .zip(cost(p, b))
                        .map_or(f64::INFINITY, |(x, y)| x + y);
                    let s = [
                        0.5 * p[0] + 0.25 * (a[0] + b[0]),
                        0.5 * p[1] + 0.25 * (a[1] + b[1]),
                    ];
                    let run = (b[0] - a[0]).hypot(b[1] - a[1]).max(1.);
                    let n = [-(b[1] - a[1]) / run, (b[0] - a[0]) / run];
                    // The smoothed point first, then it nudged either side across
                    // the line: a road moves along the contour to a bench or round
                    // a wet hollow rather than only straightening.
                    let mut best = (here, p);
                    for off in [0., 60., -60., 120., -120.] {
                        let (x, y) = (s[0] + n[0] * off, s[1] + n[1] * off);
                        let z = relief(field.seed, x, y);
                        let q = [x, y, z];
                        if z < 1. {
                            continue;
                        }
                        if let Some(c) = cost(a, q).zip(cost(q, b)).map(|(x, y)| x + y) {
                            if c < best.0 - 1e-6 {
                                best = (c, q);
                            }
                        }
                    }
                    r.points[k] = best.1;
                }
            }
            r.measure();
        }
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
        let at = |n: &str| self.sites.iter().find(|s| s.name == n)?.reached;
        let (start, goal) = (key(&at(from)?), key(&at(to)?));
        let mut edges: BTreeMap<(i64, i64), Vec<((i64, i64), f64, f64)>> = BTreeMap::new();
        let mut at_key: BTreeMap<(i64, i64), [f64; 3]> = BTreeMap::new();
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
        // The walk that takes the least time, not the fewest metres: a climb
        // costs as much as `CLIMB_M` metres of level road per metre climbed:
        // `regional_minutes` charges 0.1 min per metre climbed and 0.012 min
        // per metre walked, so a shorter way over a hill does not beat a
        // slightly longer one round it.
        const CLIMB_M: f64 = 0.1 / 0.012;
        let time = |m: f64, up: f64| m + up * CLIMB_M;
        let mut best: BTreeMap<(i64, i64), (f64, f64)> = BTreeMap::from([(start, (0., 0.))]);
        let mut before: BTreeMap<(i64, i64), (i64, i64)> = BTreeMap::new();
        let mut open = BinaryHeap::from([(Reverse((0.0f64).to_bits()), start)]);
        while let Some((Reverse(bits), here)) = open.pop() {
            let (m, up) = best[&here];
            if f64::from_bits(bits) > time(m, up) + 1e-9 {
                continue;
            }
            if here == goal {
                let mut points = vec![at_key[&goal]];
                let mut k = goal;
                while let Some(&prev) = before.get(&k) {
                    points.push(at_key[&prev]);
                    k = prev;
                }
                points.reverse();
                return Some((m, up, points));
            }
            for &(next, dm, dup) in edges.get(&here).into_iter().flatten() {
                let cost = (m + dm, up + dup);
                let t = time(cost.0, cost.1);
                if best.get(&next).is_none_or(|b| t < time(b.0, b.1)) {
                    best.insert(next, cost);
                    before.insert(next, here);
                    open.push((Reverse(t.to_bits()), next));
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

/// What a walker meets on a polyline, read from the ground and the drainage
/// rather than from how the road was planned. It is the same yardstick for the
/// built network, a straight chord and a candidate shortcut.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Audit {
    pub length_m: f64,
    /// Straight-line distance between the ends.
    pub straight_m: f64,
    pub ascent_m: f64,
    /// Steepest rise over run across any 100 m of ground (decks excluded).
    pub pitch: f64,
    /// Steepest rise over run across any 500 m of ground.
    pub sustained: f64,
    /// Separate stretches over open water.
    pub bridges: usize,
    /// Separate stretches that run through a surface channel, and their total
    /// length, and the catchment of the biggest one in drainage cells.
    pub crossings: usize,
    pub channel_m: f64,
    pub biggest_cells: u32,
    /// Metres on flooded ground (a drainage pool).
    pub pool_m: f64,
}

impl Audit {
    pub fn detour(&self) -> f64 {
        self.length_m / self.straight_m.max(1.)
    }
}

/// Why a way is turned down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Too steep over 100 m.
    Steep,
    /// Too much climbing sustained over 500 m.
    Sustained,
    /// Fords a channel bigger than the class allows.
    River,
    /// Runs too far over flooded ground.
    Bog,
}

impl Standard {
    /// Does a way meet the standard? A straight shortcut up a hillside or across
    /// a bog fails here whatever its length saves.
    pub fn admits(&self, a: &Audit) -> Result<(), Fault> {
        if a.pitch > self.pitch {
            Err(Fault::Steep)
        } else if a.sustained > self.sustained {
            Err(Fault::Sustained)
        } else if a.biggest_cells > self.max_channel_cells {
            Err(Fault::River)
        } else if a.pool_m > self.max_pool_m {
            Err(Fault::Bog)
        } else {
            Ok(())
        }
    }
}

/// Audit a polyline of island metres. Heights come from the relief, except over
/// water where the deck is the straight line between its abutments.
pub fn audit(seed: u64, drain: &Drainage, points: &[[f64; 3]]) -> Audit {
    const STEP_M: f64 = 20.;
    let mut a = Audit::default();
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return a;
    };
    a.straight_m = (first[0] - last[0]).hypot(first[1] - last[1]);
    // Resample the line every 20 m: (distance, ground height, wet, channel cells, pool).
    let mut samples: Vec<(f64, f64, bool, u32, i32)> = vec![];
    let mut at = 0.;
    for w in points.windows(2) {
        let run = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        let n = (run / STEP_M).ceil().max(1.) as usize;
        for k in 0..n {
            let t = k as f64 / n as f64;
            let (x, y) = (
                w[0][0] + (w[1][0] - w[0][0]) * t,
                w[0][1] + (w[1][1] - w[0][1]) * t,
            );
            let z = relief(seed, x, y);
            samples.push((
                at + run * t,
                z,
                z < 1.,
                drain.channel_cells(x, y),
                drain.pool_cm(x, y),
            ));
        }
        at += run;
    }
    samples.push((at, last[2], false, 0, 0));
    a.length_m = at;
    let dry = |s: &(f64, f64, bool, u32, i32)| !s.2;
    for w in samples.windows(2) {
        let run = w[1].0 - w[0].0;
        if dry(&w[0]) && dry(&w[1]) {
            a.ascent_m += (w[1].1 - w[0].1).max(0.);
        }
        if w[0].3 > 0 && !w[0].2 {
            a.channel_m += run;
        }
        if w[0].4 >= POOL_CM && !w[0].2 {
            a.pool_m += run;
        }
    }
    let mut was = (false, false);
    for s in &samples {
        let (water, stream) = (s.2, s.3 > 0 && !s.2);
        if water && !was.0 {
            a.bridges += 1;
        }
        if stream && !was.1 {
            a.crossings += 1;
        }
        if !s.2 {
            a.biggest_cells = a.biggest_cells.max(s.3);
        }
        was = (water, stream);
    }
    let climb = |window: f64| {
        let mut best = 0f64;
        for (i, s) in samples.iter().enumerate().filter(|(_, s)| dry(s)) {
            // The first sample at least `window` further on; both ends must be ground.
            if let Some(e) = samples[i..].iter().find(|e| e.0 - s.0 >= window) {
                let all_dry = samples[i..]
                    .iter()
                    .take_while(|x| x.0 <= e.0)
                    .all(|x| !x.2);
                if all_dry {
                    best = best.max((e.1 - s.1).abs() / (e.0 - s.0));
                }
            }
        }
        best
    };
    a.pitch = climb(100.);
    a.sustained = climb(500.);
    a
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

    /// Prints the route report used in docs; `RUST_TEST_NOCAPTURE=1` shows it.
    #[test]
    fn route_report() {
        for seed in [5, 7, 42] {
            let sim = crate::Sim::new(seed, crate::VILLAGE);
            let net = sim.roads();
            let d = sim.drainage();
            eprintln!(
                "seed {seed}: {} routes {:.1} km, {} bridges, unreached {:?}",
                net.routes.len(),
                net.total_km(),
                net.bridge_count(),
                net.unreached().iter().map(|s| &s.name).collect::<Vec<_>>()
            );
            for (a, b) in [
                ("Lantern Bay", "Storm Cape Light"),
                ("Kettle Reach", "Lantern Bay"),
            ] {
                let Some((m, up, pts)) = net.path(a, b) else {
                    eprintln!("  {a} -> {b}: NO PATH");
                    continue;
                };
                eprintln!("  {a} -> {b}: path {m:.0} m up {up:.0} m {:?}", audit(seed, d, &pts));
                let chord = [pts[0], *pts.last().unwrap()];
                eprintln!("    straight chord {:?}", audit(seed, d, &chord));
            }
        }
        panic!("report only");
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
