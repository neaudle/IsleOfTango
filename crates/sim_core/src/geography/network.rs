//! A regional road network derived from the island's relief.
//!
//! Nothing here is authored. Given the seed, the settlements and the land
//! landmarks, a least-cost search over the relief decides where a road can go
//! (never into water, never up a cliff), settlements are joined first and every
//! reachable landmark then branches off the nearest existing road, and a
//! detour check adds shortcuts where the network makes travellers go the long
//! way round. The result is derived state, rebuilt identically on restore, so
//! it adds nothing to a save and changes no resident's behaviour.
use super::relief;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

/// Grid pitch in metres. Roads are planned on this lattice, not smoothed.
pub const CELL: f64 = 200.;
const MIN_X: f64 = -12000.;
const MIN_Y: f64 = -9000.;
const COLS: usize = 220;
const ROWS: usize = 100;
/// Steepest grade a cart road is allowed, as rise over run.
const ROAD_GRADE: f64 = 0.12;
/// Steepest grade a foot track is allowed.
const TRACK_GRADE: f64 = 0.28;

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
    pub max_grade: f64,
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

struct Field {
    z: Vec<f64>,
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
        Self { z }
    }
    fn at(&self, c: Cell) -> f64 {
        self.z[c.1 * COLS + c.0]
    }
    fn land(&self, c: Cell) -> bool {
        self.at(c) >= 1.
    }
    fn neighbours(c: Cell) -> impl Iterator<Item = (Cell, f64)> {
        (-1i32..=1)
            .flat_map(move |dy| (-1i32..=1).map(move |dx| (dx, dy)))
            .filter(|d| *d != (0, 0))
            .filter_map(move |(dx, dy)| {
                let x = c.0 as i32 + dx;
                let y = c.1 as i32 + dy;
                ((0..COLS as i32).contains(&x) && (0..ROWS as i32).contains(&y)).then(|| {
                    (
                        (x as usize, y as usize),
                        CELL * f64::from(dx * dx + dy * dy).sqrt(),
                    )
                })
            })
    }
    /// Cost in equivalent metres of one step, or `None` if the step is not allowed.
    fn step(&self, a: Cell, b: Cell, run: f64, limit: f64) -> Option<f64> {
        if !self.land(b) {
            return None;
        }
        let grade = (self.at(b) - self.at(a)).abs() / run;
        if grade > limit {
            return None;
        }
        // Gentle ground is nearly free; grades are charged quadratically, and
        // the shore's soft ground costs a little extra.
        let wet = if self.at(b) < 6. { 0.4 } else { 0. };
        Some(run * (1. + (grade / 0.06).powi(2) + wet))
    }
}

/// Multi-source least-cost search. Returns cost and predecessor maps.
fn search(
    field: &Field,
    sources: &[Cell],
    limit: f64,
) -> (BTreeMap<Cell, f64>, BTreeMap<Cell, Cell>) {
    let mut cost: BTreeMap<Cell, f64> = BTreeMap::new();
    let mut prev = BTreeMap::new();
    // Heap keys are integer millimetres so ordering is exact and deterministic.
    let mut heap = BinaryHeap::new();
    for &s in sources {
        cost.insert(s, 0.);
        heap.push(Reverse((0u64, s)));
    }
    while let Some(Reverse((c, at))) = heap.pop() {
        if c as f64 / 1000. > cost[&at] + 1e-6 {
            continue;
        }
        for (next, run) in Field::neighbours(at) {
            let Some(step) = field.step(at, next, run, limit) else {
                continue;
            };
            let total = cost[&at] + step;
            if cost.get(&next).is_none_or(|old| total < *old - 1e-9) {
                cost.insert(next, total);
                prev.insert(next, at);
                heap.push(Reverse(((total * 1000.) as u64, next)));
            }
        }
    }
    (cost, prev)
}

fn trace(prev: &BTreeMap<Cell, Cell>, mut at: Cell) -> Vec<Cell> {
    let mut path = vec![at];
    while let Some(&p) = prev.get(&at) {
        path.push(p);
        at = p;
    }
    path.reverse();
    path
}

fn nearest_land(field: &Field, p: [f64; 2]) -> Option<Cell> {
    let home = cell_of(p)?;
    (0..12i32)
        .flat_map(|r| {
            (-r..=r).flat_map(move |dy| {
                (-r..=r)
                    .filter(move |dx| dx.abs().max(dy.abs()) == r)
                    .map(move |dx| (dx, dy))
            })
        })
        .filter_map(|(dx, dy)| {
            let x = home.0 as i32 + dx;
            let y = home.1 as i32 + dy;
            ((0..COLS as i32).contains(&x) && (0..ROWS as i32).contains(&y))
                .then(|| (x as usize, y as usize))
        })
        .find(|c| field.land(*c))
}

impl RoadNetwork {
    /// `places` are the settlements and landmarks to join, settlements first.
    pub fn new(seed: u64, places: &[(String, Kind, [f64; 2])]) -> Self {
        let field = Field::new(seed);
        let mut net = Self::default();
        let mut cells: Vec<Option<Cell>> = vec![];
        for (name, kind, at) in places {
            let cell = nearest_land(&field, *at);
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
        // Cells already part of the network, with the site or junction name
        // that owns them, so a later branch knows what it joined.
        let mut owner: BTreeMap<Cell, String> = BTreeMap::new();
        let mut joined = vec![false; places.len()];
        let first = places
            .iter()
            .position(|p| p.1 == Kind::Settlement)
            .filter(|i| cells[*i].is_some());
        let Some(first) = first else {
            return net;
        };
        owner.insert(cells[first].unwrap(), places[first].0.clone());
        joined[first] = true;
        // Join in order of how cheaply each site reaches the network, so the
        // trunk forms between settlements before spurs hang off it.
        for class_pass in [Kind::Settlement, Kind::Landmark] {
            let limit = if class_pass == Kind::Settlement {
                ROAD_GRADE
            } else {
                TRACK_GRADE
            };
            loop {
                let sources: Vec<Cell> = owner.keys().copied().collect();
                let (cost, prev) = search(&field, &sources, limit);
                let next = (0..places.len())
                    .filter(|&i| !joined[i] && places[i].1 == class_pass)
                    .filter_map(|i| {
                        let c = cells[i]?;
                        Some((cost.get(&c).copied()?, i, c))
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                let Some((_, i, c)) = next else { break };
                let path = trace(&prev, c);
                let join = {
                    let at = path[0];
                    let site = (0..places.len()).find(|&k| cells[k] == Some(at));
                    site.map_or_else(
                        || {
                            let [x, y] = centre(at);
                            format!("junction {:.1},{:.1} km", x / 1000., y / 1000.)
                        },
                        |k| places[k].0.clone(),
                    )
                };
                net.add(
                    &field,
                    if class_pass == Kind::Settlement {
                        Class::Road
                    } else {
                        Class::Track
                    },
                    &join,
                    &places[i].0,
                    &path,
                );
                for cell in &path {
                    owner.entry(*cell).or_insert_with(|| places[i].0.clone());
                }
                owner.insert(c, places[i].0.clone());
                joined[i] = true;
            }
        }
        net.shortcuts(&field, places, &cells);
        net
    }

    fn add(&mut self, field: &Field, class: Class, from: &str, to: &str, path: &[Cell]) {
        if path.len() < 2 {
            return;
        }
        let points: Vec<[f64; 3]> = path
            .iter()
            .map(|&c| {
                let [x, y] = centre(c);
                [x, y, field.at(c)]
            })
            .collect();
        let (mut length_m, mut ascent_m, mut max_grade) = (0., 0., 0f64);
        for w in points.windows(2) {
            let run = (w[0][0] - w[1][0]).hypot(w[0][1] - w[1][1]);
            let rise = w[1][2] - w[0][2];
            length_m += run;
            ascent_m += rise.max(0.);
            max_grade = max_grade.max(rise.abs() / run);
        }
        self.routes.push(Route {
            class,
            from: from.into(),
            to: to.into(),
            points,
            length_m,
            ascent_m,
            max_grade,
        });
    }

    /// Distance along the built network between two lattice points, if connected.
    fn network_distance(&self, a: Cell, b: Cell) -> Option<f64> {
        let mut graph: BTreeMap<Cell, Vec<(Cell, f64)>> = BTreeMap::new();
        for r in &self.routes {
            let cs: Vec<Cell> = r
                .points
                .iter()
                .map(|p| cell_of([p[0], p[1]]).unwrap())
                .collect();
            for w in cs.windows(2) {
                let d =
                    (centre(w[0])[0] - centre(w[1])[0]).hypot(centre(w[0])[1] - centre(w[1])[1]);
                graph.entry(w[0]).or_default().push((w[1], d));
                graph.entry(w[1]).or_default().push((w[0], d));
            }
        }
        let mut dist: BTreeMap<Cell, f64> = BTreeMap::from([(a, 0.)]);
        let mut heap = BinaryHeap::from([Reverse((0u64, a))]);
        while let Some(Reverse((d, at))) = heap.pop() {
            if at == b {
                return Some(d as f64 / 1000.);
            }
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
        None
    }

    /// Where the road network forces a long detour between two sites, build the
    /// direct link if it is much shorter. This is how loops appear.
    fn shortcuts(
        &mut self,
        field: &Field,
        places: &[(String, Kind, [f64; 2])],
        cells: &[Option<Cell>],
    ) {
        let mut ids: Vec<usize> = (0..places.len()).filter(|&i| cells[i].is_some()).collect();
        ids.sort();
        for pass in 0..4 {
            let mut best: Option<(f64, usize, usize, Vec<Cell>)> = None;
            for (n, &i) in ids.iter().enumerate() {
                for &j in &ids[n + 1..] {
                    let (a, b) = (cells[i].unwrap(), cells[j].unwrap());
                    let Some(around) = self.network_distance(a, b) else {
                        continue;
                    };
                    let direct = (centre(a)[0] - centre(b)[0]).hypot(centre(a)[1] - centre(b)[1]);
                    // Only worth a new link if it is plausible: the network
                    // path is a clear detour and the link itself is not long.
                    if around < 1.4 * direct || direct > 14000. {
                        continue;
                    }
                    let (cost, prev) = search(field, &[a], ROAD_GRADE);
                    let Some(&price) = cost.get(&b) else { continue };
                    let path = trace(&prev, b);
                    let length: f64 = path.len() as f64 * CELL;
                    if price < 0.75 * around && length < 0.75 * around {
                        let saving = around - price;
                        if best.as_ref().is_none_or(|x| saving > x.0) {
                            best = Some((saving, i, j, path));
                        }
                    }
                }
            }
            let Some((_, i, j, path)) = best else { break };
            let _ = pass;
            self.add(field, Class::Shortcut, &places[i].0, &places[j].0, &path);
        }
    }

    /// Shortest way along the built roads between two named sites, as metres
    /// of road and metres climbed. Routes join wherever they share a point, so
    /// a junction in the middle of another route connects like any other.
    pub fn distance(&self, from: &str, to: &str) -> Option<(f64, f64)> {
        let key = |p: &[f64; 3]| ((p[0] * 10.).round() as i64, (p[1] * 10.).round() as i64);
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
    pub fn total_km(&self) -> f64 {
        self.routes.iter().map(|r| r.length_m).sum::<f64>() / 1000.
    }
    pub fn unreached(&self) -> Vec<&Site> {
        self.sites
            .iter()
            .filter(|s| {
                !self
                    .routes
                    .iter()
                    .any(|r| r.from == s.name || r.to == s.name)
                    && s.reached.is_none_or(|_| {
                        self.sites.iter().filter(|o| o.reached.is_some()).count() > 1
                    })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places() -> Vec<(String, Kind, [f64; 2])> {
        vec![
            ("Kettle Reach".into(), Kind::Settlement, [0., 0.]),
            ("Lantern Bay".into(), Kind::Settlement, [20000., 0.]),
            ("West Stack".into(), Kind::Landmark, [-8700., 800.]),
            ("Needle Peak".into(), Kind::Landmark, [9500., -2200.]),
            ("Crater Lake".into(), Kind::Landmark, [13600., -900.]),
            ("Storm Cape".into(), Kind::Landmark, [27700., -4300.]),
            ("Cold Spring".into(), Kind::Landmark, [19200., -2200.]),
            ("Basalt Cut".into(), Kind::Landmark, [4900., -3200.]),
        ]
    }

    fn sim_net(seed: u64) -> RoadNetwork {
        let sim = crate::Sim::new(seed, crate::VILLAGE);
        (*sim.network).clone()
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
            let f = Field::new(seed);
            for r in &net.routes {
                let limit = if r.class == Class::Track {
                    TRACK_GRADE
                } else {
                    ROAD_GRADE
                };
                assert!(r.max_grade <= limit + 1e-9, "{:?} {}", r.class, r.to);
                for p in &r.points {
                    let c = cell_of([p[0], p[1]]).unwrap();
                    assert!(f.land(c), "{} -> {} enters water at {p:?}", r.from, r.to);
                }
            }
            // A site is either on the network or honestly reported as cut off.
            let cut: Vec<_> = net.unreached().iter().map(|s| s.name.clone()).collect();
            // West Stack is a sea stack; on a rough seed a steep summit or a
            // shoal's shore may also stay cut off, but most places are reached.
            assert!(
                cut.contains(&"West Stack".to_string()),
                "seed {seed}: {cut:?}"
            );
            assert!(cut.len() * 2 <= net.sites.len(), "seed {seed}: {cut:?}");
            assert!(net.sites.iter().take(2).all(|s| !cut.contains(&s.name)));
        }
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
