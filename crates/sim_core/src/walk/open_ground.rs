//! Open ground between places: a line a resident may walk instead of the
//! established route when the ground allows it and the route goes a long way
//! round.
//!
//! The lines are surveyed once, when a scenario is built, from the same seeded
//! ground the trails lie on: a line that meets the sea, standing water, a cliff
//! face or a building's walls is never laid, and only public outdoor places
//! are joined, so nobody walks through a closed door. The line is saved with
//! the scenario like a trail. Whether to take it is the walker's choice at each
//! departure, by the minutes it saves against the route for the same stretch:
//! slope and climb cost both ways, bare ground is slower than a made trail
//! until feet wear a line in it, and fog, a gale, or rain and frost on steep
//! ground make it unwise however much it would save. A load, a cart or a truck
//! keeps to the route. Each pass treads the line like any trail, so a line
//! many people choose wears into a visible desire path, and a worn line is
//! quicker, so the island learns its shortcuts.
use super::roads::TREAD_MAX;
use super::*;
use crate::geography::{Drainage, ground::Ground};

/// A surveyed line across open ground between two outdoor places, saved with
/// the scenario. `line` runs from `from`'s anchor to `to`'s on the ground.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CrossingLine {
    pub from: String,
    pub to: String,
    pub line: Vec<Waypoint>,
    /// Steepest grade anywhere along the line, rise over run.
    pub steepest: f64,
}

/// A crossing resolved against the room list: its ends, both directions of
/// the walk and the trail sections it is trodden as.
#[derive(Clone, Debug)]
pub struct Crossing {
    pub a: Id,
    pub b: Id,
    forward: Leg,
    back: Leg,
    /// Street sections, in order from `a` to `b`.
    pub segments: Vec<usize>,
    pub steepest: f64,
    /// Lowest surveyed ground, relative to mean sea level, for a tidal line.
    pub tidal_sill: Option<f64>,
}

/// One step of a journey: the next room, over open ground when `crossing`
/// names the line, else along the established route.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Hop {
    pub to: Id,
    pub crossing: Option<Id>,
}

/// Open ground a walker could take from here instead of the route, and what
/// would make it unwise just now.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OpenGround {
    pub crossing: Id,
    /// Where the line comes back to the route.
    pub to: Id,
    /// Rooms of the route it leaves out before `to`.
    skip: usize,
    /// Paced minutes across the open ground, and by the route.
    pub minutes: Minute,
    pub road: Minute,
    pub unwise: Option<&'static str>,
}

/// What open ground meant to each walking departure this run, counted where
/// the walker sets out so a quiet week can be told apart: no line on the way,
/// a line that loses on time (dropped before any event is written), a line
/// weather or a load rules out, or a line walked. Not saved.
#[derive(Clone, Debug, Default)]
pub struct OpenGroundTally {
    /// Departures on foot where no surveyed line rejoins the route ahead.
    pub no_line: u64,
    /// A line rejoins the route but takes over `WORTH_PCT` of its minutes.
    pub slower: u64,
    /// A line wins on time but weather, ground, a load or a crowd at the far
    /// end keeps the walker to the route.
    pub ruled_out: u64,
    /// The walker struck out across the line.
    pub chosen: u64,
    /// The nearest misses on time, one per line and direction, closest first.
    pub misses: Vec<OpenGroundMiss>,
}

/// A walker who could have left the route here but for the time it saves.
#[derive(Clone, Debug)]
pub struct OpenGroundMiss {
    pub person: Id,
    pub crossing: Id,
    pub from: Id,
    pub to: Id,
    /// Paced minutes across open ground, and by the route.
    pub minutes: Minute,
    pub road: Minute,
    /// The line's tread at its first section when they set out.
    pub tread: u8,
    pub minute: Minute,
    pub weather: Weather,
    pub rain_mm: u32,
}

/// Nearest misses kept in the tally.
const MISSES: usize = 8;

/// Spacing of survey samples along a line, in metres.
const SAMPLE_M: f64 = 30.;
/// Ground steeper than this, rise over run, is a cliff or scree face: nobody
/// walks it, in any weather.
pub(crate) const CLIFF_GRADE: f64 = 0.5;
/// Ground this steep turns treacherous when wet or frozen.
pub(crate) const STEEP_GRADE: f64 = 0.25;
/// Clearance a line keeps from a building's walls.
const WALL_CLEARANCE_M: f64 = 3.;
/// Bare ground is this much slower than a made trail; a well-trodden line is not.
const ROUGH: f64 = 0.25;
/// A line is laid only if, unworn and in dry weather, it costs at most this
/// share of the established route's effort for the same stretch.
const SURVEY_SHARE: f64 = 0.8;
/// A walker leaves the route only for a clear saving: open ground must take at
/// most this percentage of the route's minutes.
const WORTH_PCT: Minute = 85;
/// Daily rain, in millimetres, that leaves open ground waterlogged.
const WATERLOGGED_MM: u32 = 15;
const MAX_CROSSINGS: usize = 6;
const MAX_PER_PLACE: usize = 2;

fn tidal_sill(points: &[Waypoint]) -> Option<f64> {
    let sea = crate::geography::ground::SEA_LEVEL;
    let low = points.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min);
    // Both ends must remain above even a spring high tide.
    (low <= sea + 0.25 && points.first()?[2] > sea + 0.8 && points.last()?[2] > sea + 0.8)
        .then_some(low - sea)
}

fn flat(a: Waypoint, b: Waypoint) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Horizontal metres and metres climbed along a polyline, in its own direction.
fn measure(points: &[Waypoint]) -> (f64, f64) {
    points.windows(2).fold((0., 0.), |(m, up), w| {
        (m + flat(w[0], w[1]), up + (w[1][2] - w[0][2]).max(0.))
    })
}

/// The walking effort of a stretch in minutes, by the regional rule.
fn effort(metres: f64, climb: f64) -> f64 {
    metres / 5000. * 60. + climb / 10.
}

/// Distance from `p` to the segment `a`-`b`, on the map.
fn to_segment(p: [f64; 2], a: Waypoint, b: Waypoint) -> f64 {
    let v = [b[0] - a[0], b[1] - a[1]];
    let l = (v[0] * v[0] + v[1] * v[1]).max(1e-9);
    let t = (((p[0] - a[0]) * v[0] + (p[1] - a[1]) * v[1]) / l).clamp(0., 1.);
    (p[0] - a[0] - v[0] * t).hypot(p[1] - a[1] - v[1] * t)
}

/// What bars open ground: standing water and buildings, on the seeded ground.
pub(crate) struct Barriers<'a> {
    ground: &'a Ground,
    drainage: Drainage,
    walls: Vec<([f64; 2], f64)>,
}

impl<'a> Barriers<'a> {
    pub(crate) fn new(seed: u64, ground: &'a Ground, d: &Content) -> Self {
        Self {
            ground,
            drainage: Drainage::new(seed),
            walls: d
                .rooms
                .iter()
                .filter(|r| !r.outdoor && r.building != "outside")
                .map(|r| ([r.x, r.y], r.width.hypot(r.depth) / 2. + WALL_CLEARANCE_M))
                .collect(),
        }
    }

    /// Why a walker cannot pass between sampled points. Tidal surveys can
    /// sample shallower ground while keeping the other barriers intact.
    fn barrier_above(
        &self,
        a: Waypoint,
        b: Waypoint,
        walls: bool,
        floor: f64,
    ) -> Option<&'static str> {
        let run = flat(a, b).max(1e-6);
        if (b[2] - a[2]).abs() / run > CLIFF_GRADE {
            return Some("cliff");
        }
        if b[2] < floor {
            return Some("sea");
        }
        if self
            .drainage
            .pools()
            .any(|pool| b[2] < pool.level && pool.has_vertex(b[0], b[1]))
        {
            return Some("standing water");
        }
        if walls && self.walls.iter().any(|&(c, r)| to_segment(c, a, b) < r) {
            return Some("walls");
        }
        None
    }

    /// The line through `via` sampled on the ground from `start` to `end`, and
    /// its steepest grade, or `None` where anything bars it.
    fn lay(
        &self,
        start: Waypoint,
        via: &[[f64; 2]],
        end: Waypoint,
        tidal: bool,
    ) -> Option<(Vec<Waypoint>, f64)> {
        let mut corners = vec![[start[0], start[1]]];
        corners.extend_from_slice(via);
        corners.push([end[0], end[1]]);
        let mut points = vec![start];
        for w in corners.windows(2) {
            let span = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
            let spacing = if tidal { 5. } else { SAMPLE_M };
            let n = (span / spacing).ceil().max(1.) as usize;
            for step in 1..=n {
                let u = step as f64 / n as f64;
                let (x, y) = (
                    w[0][0] + (w[1][0] - w[0][0]) * u,
                    w[0][1] + (w[1][1] - w[0][1]) * u,
                );
                points.push([x, y, self.ground.height(x, y)]);
            }
        }
        *points.last_mut()? = end;
        let last = points.len() - 2;
        let floor = if tidal {
            crate::geography::ground::SEA_LEVEL - 0.2
        } else {
            0.
        };
        let mut steepest: f64 = 0.;
        for (k, w) in points.windows(2).enumerate() {
            // The end places' own ground is levelled and walkable.
            let end_ground = k == last;
            if !end_ground && self.barrier_above(w[0], w[1], k != 0, floor).is_some() {
                return None;
            }
            if end_ground && (w[1][2] - w[0][2]).abs() / flat(w[0], w[1]).max(1e-6) > CLIFF_GRADE {
                return None;
            }
            steepest = steepest.max((w[1][2] - w[0][2]).abs() / flat(w[0], w[1]).max(1e-6));
        }
        Some((points, steepest))
    }
}

impl Content {
    /// A room and the rooms above it, out to the root of its tree.
    fn ancestry(&self, r: Id) -> Vec<Id> {
        let mut out = vec![r];
        let mut at = r;
        for _ in 0..self.rooms.len() {
            let up = self.rooms[at].parent;
            if up == at {
                break;
            }
            out.push(up);
            at = up;
        }
        out
    }

    /// The rooms a walk from `a` to `b` passes through on the room tree,
    /// both ends included, or `None` when the two never meet.
    fn tree_walk(&self, a: Id, b: Id) -> Option<Vec<Id>> {
        let (up, down) = (self.ancestry(a), self.ancestry(b));
        let meet = up.iter().position(|r| down.contains(r))?;
        let below = down.iter().position(|&r| r == up[meet])?;
        let mut out = up[..=meet].to_vec();
        out.extend(down[..below].iter().rev());
        Some(out)
    }

    /// The established route's ground between two rooms, from `a` to `b`, or
    /// `None` when it goes by ferry, by boat or up stairs.
    fn route_ground(&self, a: Id, b: Id) -> Option<Vec<Waypoint>> {
        let (up, down) = (self.ancestry(a), self.ancestry(b));
        let meet = *up.iter().find(|&&r| down.contains(&r))?;
        // Each room's own edge, laid from its parent out to it.
        let edge = |r: Id| -> Option<Vec<Waypoint>> {
            let room = &self.rooms[r];
            if matches!(room.portal, Portal::Ferry | Portal::Sea | Portal::Stairs) {
                return None;
            }
            let p = &self.rooms[room.parent];
            Some(if room.trail.len() >= 2 {
                room.trail.clone()
            } else {
                vec![[p.x, p.y, p.z], [room.x, room.y, room.z]]
            })
        };
        let mut points = vec![];
        for &r in up.iter().take_while(|&&r| r != meet) {
            let mut e = edge(r)?;
            e.reverse();
            points.extend(e);
        }
        let descent: Vec<Id> = down.iter().take_while(|&&r| r != meet).copied().collect();
        for &r in descent.iter().rev() {
            points.extend(edge(r)?);
        }
        Some(points)
    }

    /// Lay the open-ground lines worth walking: between public outdoor
    /// places whose established route goes well out of the way, where the
    /// ground between them is clear of sea, standing water, cliffs and walls.
    /// Lines that lie on somebody's daily walk between home and work come
    /// first, then the strongest of the rest; at most two from any one place.
    ///
    /// Ranking by saving alone laid every line between dead-end places (a
    /// meadow and a yard, two lookouts) that no resident's ordinary walk
    /// passes both ends of, so on seed 42 nobody ever stood at one end with
    /// the other on the route ahead and no line was ever weighed. The walker
    /// still decides each trip by time, weather and load; this only puts the
    /// lines where people already walk the long way round.
    pub(crate) fn survey_crossings(&mut self, seed: u64, ground: &Ground) {
        self.crossings.clear();
        let n = self.rooms.len();
        let commutes: Vec<Vec<Id>> = self
            .people
            .iter()
            .filter(|p| p.machine.is_none() && p.home < n && p.job < n && p.home != p.job)
            .filter_map(|p| self.tree_walk(p.home, p.job))
            .collect();
        let open: Vec<Id> = (0..self.rooms.len())
            .filter(|&j| {
                let r = &self.rooms[j];
                r.outdoor
                    && r.rule() == Entry::Public
                    && r.ferry.is_none()
                    && !matches!(r.portal, Portal::Ferry | Portal::Sea | Portal::Stairs)
                    && r.parent != j
            })
            .collect();
        let mut barriers = None;
        let mut tidal = Vec::new();
        let mut found: Vec<(bool, f64, Id, Id, Vec<Waypoint>, f64)> = vec![];
        for (k, &a) in open.iter().enumerate() {
            for &b in &open[k + 1..] {
                let (ra, rb) = (&self.rooms[a], &self.rooms[b]);
                let (start, end) = ([ra.x, ra.y, ra.z], [rb.x, rb.y, rb.z]);
                let straight = flat(start, end);
                if !(150. ..=6000.).contains(&straight) {
                    continue;
                }
                let Some(route) = self.route_ground(a, b) else {
                    continue;
                };
                let (route_m, climb_ab) = measure(&route);
                let mut back = route.clone();
                back.reverse();
                let (_, climb_ba) = measure(&back);
                let (road_ab, road_ba) = (effort(route_m, climb_ab), effort(route_m, climb_ba));
                // Flat and dead straight, the open ground must still win.
                if effort(straight * (1. + ROUGH), 0.) > SURVEY_SHARE * road_ab.max(road_ba) {
                    continue;
                }
                let barriers = barriers.get_or_insert_with(|| Barriers::new(seed, ground, self));
                let (dx, dy) = (
                    (end[0] - start[0]) / straight,
                    (end[1] - start[1]) / straight,
                );
                let mid = [(start[0] + end[0]) / 2., (start[1] + end[1]) / 2.];
                let commuters = commutes
                    .iter()
                    .filter(|w| w.contains(&a) && w.contains(&b))
                    .count();
                let mut best: Option<(f64, Vec<Waypoint>, f64)> = None;
                for offset in [0., 0.2, -0.2, 0.4, -0.4] {
                    let via: Vec<[f64; 2]> = if offset == 0. {
                        vec![]
                    } else {
                        let o = offset * straight;
                        vec![[mid[0] - dy * o, mid[1] + dx * o]]
                    };
                    if commuters > 0
                        && let Some((line, steepest)) = barriers.lay(start, &via, end, true)
                        && tidal_sill(&line).is_some()
                    {
                        let (m, up) = measure(&line);
                        let (_, down) = measure(&line.iter().copied().rev().collect::<Vec<_>>());
                        let share = (effort(m * (1. + ROUGH), up) / road_ab)
                            .max(effort(m * (1. + ROUGH), down) / road_ba);
                        if share <= SURVEY_SHARE && m < route_m {
                            tidal.push((commuters, share, a, b, line, steepest));
                        }
                    }
                    let Some((line, steepest)) = barriers.lay(start, &via, end, false) else {
                        continue;
                    };
                    let (m, up) = measure(&line);
                    let mut rev = line.clone();
                    rev.reverse();
                    let (_, down) = measure(&rev);
                    let share = (effort(m * (1. + ROUGH), up) / road_ab)
                        .min(effort(m * (1. + ROUGH), down) / road_ba);
                    if share <= SURVEY_SHARE && best.as_ref().is_none_or(|b| share < b.0) {
                        best = Some((share, line, steepest));
                    }
                }
                if let Some((share, line, steepest)) = best {
                    let walked = commutes.iter().any(|w| w.contains(&a) && w.contains(&b));
                    found.push((walked, share, a, b, line, steepest));
                }
            }
        }
        found.sort_by(|x, y| {
            y.0.cmp(&x.0)
                .then(x.1.total_cmp(&y.1))
                .then((x.2, x.3).cmp(&(y.2, y.3)))
        });
        let mut uses = vec![0; self.rooms.len()];
        for (_, _, a, b, line, steepest) in found {
            if self.crossings.len() >= MAX_CROSSINGS {
                break;
            }
            if uses[a] >= MAX_PER_PLACE || uses[b] >= MAX_PER_PLACE {
                continue;
            }
            uses[a] += 1;
            uses[b] += 1;
            self.crossings.push(CrossingLine {
                from: self.rooms[a].key.clone(),
                to: self.rooms[b].key.clone(),
                line,
                steepest,
            });
        }
        tidal.sort_by(|x, y| y.0.cmp(&x.0).then(x.1.total_cmp(&y.1)));
        if let Some((_, _, a, b, line, steepest)) = tidal.into_iter().find(|entry| {
            let a = &self.rooms[entry.2].key;
            let b = &self.rooms[entry.3].key;
            !self.crossings.iter().any(|c| &c.from == a && &c.to == b)
        }) {
            self.crossings.push(CrossingLine {
                from: self.rooms[a].key.clone(),
                to: self.rooms[b].key.clone(),
                line,
                steepest,
            });
        }
    }

    /// Resolve the saved lines and tread them as trail sections.
    pub(crate) fn build_crossings(
        &self,
        links: &[Link],
        districts: &[Id],
        streets: &mut Vec<Street>,
    ) -> Result<Vec<Crossing>, String> {
        let mut out = vec![];
        for c in &self.crossings {
            let find = |key: &str| {
                self.rooms
                    .iter()
                    .position(|r| r.key == key)
                    .ok_or_else(|| format!("unknown crossing end {key:?}"))
            };
            let (a, b) = (find(&c.from)?, find(&c.to)?);
            if a == b || c.line.len() < 2 || !self.rooms[a].outdoor || !self.rooms[b].outdoor {
                return Err(format!("invalid crossing from {} to {}", c.from, c.to));
            }
            let mut points = c.line.clone();
            points[0] = links[a].anchor;
            *points.last_mut().unwrap() = links[b].anchor;
            let mut segments = vec![];
            for w in points.windows(2) {
                if w[0] == w[1] {
                    continue;
                }
                segments.push(streets.len());
                streets.push(Street {
                    a: w[0],
                    b: w[1],
                    town: districts[a],
                    road: false,
                    trail: true,
                });
            }
            let tidal_sill = tidal_sill(&points);
            let forward = Leg::new(points.clone());
            points.reverse();
            out.push(Crossing {
                a,
                b,
                forward,
                back: Leg::new(points),
                segments,
                steepest: c.steepest,
                tidal_sill,
            });
        }
        Ok(out)
    }

    pub fn crossings(&self) -> &[Crossing] {
        &self.index.crossings
    }

    /// The open-ground line joining two rooms, either way round.
    pub fn crossing_between(&self, a: Id, b: Id) -> Option<Id> {
        (0..self.index.crossings.len()).find(|&c| self.crossing_joins(c, a, b))
    }

    pub fn crossing_joins(&self, c: Id, a: Id, b: Id) -> bool {
        self.index
            .crossings
            .get(c)
            .is_some_and(|x| (x.a, x.b) == (a, b) || (x.b, x.a) == (a, b))
    }

    /// The open-ground walk from one end of the line.
    pub fn crossing_leg(&self, c: Id, from: Id) -> &Leg {
        let x = &self.index.crossings[c];
        if from == x.a { &x.forward } else { &x.back }
    }

    /// The ground a traveller between two rooms walks: the open-ground line
    /// when `crossing` names one joining them, else the established route.
    pub fn travel_leg(&self, from: Id, to: Id, crossing: Option<Id>) -> &Leg {
        match crossing {
            Some(c) if self.crossing_joins(c, from, to) => self.crossing_leg(c, from),
            _ => self.leg(from, to),
        }
    }

    /// Whether a walk from `from` to `to` is a single step: a room edge, or
    /// the named open-ground line.
    pub fn travel_step(&self, from: Id, to: Id, crossing: Option<Id>) -> bool {
        self.adjacent(from, to)
            || self.ferry_bypass_leg(from, to).is_some()
            || crossing.is_some_and(|c| self.crossing_joins(c, from, to))
    }

    /// The crossing a trail section belongs to, if it is open ground.
    pub fn crossing_of_section(&self, section: Id) -> Option<Id> {
        self.index
            .crossings
            .iter()
            .position(|c| c.segments.contains(&section))
    }
}

impl Sim {
    /// Minutes across open ground from one end of the line, before pace:
    /// bare ground slows the walker until feet wear a line, the day's rain
    /// makes it heavier going, and the climb costs as it does on any trail.
    pub(crate) fn crossing_minutes(&self, c: Id, from: Id) -> Minute {
        let d = &self.s.data;
        let x = &d.crossings()[c];
        let rain = geography::rain_mm(self.s.seed, self.s.clock.now / 1440) as f64;
        let mut metres = 0.;
        for &id in &x.segments {
            let s = &d.streets()[id];
            let tread = self.s.surfaces[id].tread.min(TREAD_MAX) as f64;
            metres += flat(s.a, s.b) * (1. + ROUGH * (1. - tread / 100.) + rain / 120.);
        }
        self.weather_drag(regional_minutes(metres, d.crossing_leg(c, from).ascent()))
    }

    /// What keeps this walker to the made way whatever the ground: a load,
    /// wheels, a vehicle. `act` is what the journey is for.
    pub(crate) fn load_reason(&self, i: Id, act: Option<Act>) -> Option<&'static str> {
        let p = self.s.data.people.get(i)?;
        if p.machine.is_some() {
            return Some("wheels keep to the made way");
        }
        let a = self.agents.get(i)?;
        if self.hauling_freight(i) || self.on_service_run(i) {
            return Some("a cart or truck keeps to the road");
        }
        if self
            .road_patch_view(i)
            .is_some_and(|patch| patch.load().is_some())
        {
            return Some("the basalt stays on the road");
        }
        if a.carried.is_some() || a.order.is_some() || matches!(act, Some(Act::Fetch | Act::Supply))
        {
            return Some("a heavy load is safer on the trail");
        }
        if self.parcel_carrier(i) {
            return Some("the parcels stay on the path");
        }
        if a.hunt_cargo.is_some() {
            return Some("a carcass is carried home by the trail");
        }
        None
    }

    /// Weather that makes this line unwise just now, however much it saves.
    pub(crate) fn open_ground_hazard(&self, c: Id) -> Option<&'static str> {
        let w = self.weather();
        let steep = self.s.data.crossings()[c].steepest >= STEEP_GRADE;
        if w.fog {
            Some("fog hides the way across the open ground")
        } else if w.wind_kmh >= 50 {
            Some("a gale is sweeping the open ground")
        } else if geography::rain_mm(self.s.seed, self.s.clock.now / 1440) >= WATERLOGGED_MM {
            Some("the open ground is waterlogged")
        } else if steep && w.precip {
            Some("rain has made the steep ground slick")
        } else if steep && w.celsius <= 0 {
            Some("frost lies on the steep ground")
        } else {
            None
        }
    }

    /// Every line from `here` that rejoins the route `ahead`, timed against
    /// the route for the same stretch, whether or not it saves enough.
    fn open_ground_options(&self, i: Id, here: Id, ahead: &[Id]) -> Vec<OpenGround> {
        let d = &self.s.data;
        let mut out = vec![];
        for (c, x) in d.crossings().iter().enumerate() {
            let other = if x.a == here {
                x.b
            } else if x.b == here {
                x.a
            } else {
                continue;
            };
            let Some(skip) = ahead.iter().position(|&r| r == other) else {
                continue;
            };
            let mut road = 0;
            let mut at = here;
            for &next in &ahead[..=skip] {
                road += self.paced_minutes(i, self.leg_minutes(at, next));
                at = next;
            }
            out.push(OpenGround {
                crossing: c,
                to: other,
                skip,
                minutes: self.walking_party_minutes(i, self.crossing_minutes(c, here)),
                road,
                unwise: None,
            });
        }
        out
    }

    /// The best open ground from `here` that rejoins the route `ahead`, if it
    /// saves enough to be worth leaving the route. A sensible line is
    /// preferred to an unwise one; an unwise one is still returned so the
    /// walker's reason for keeping to the route can be told.
    pub(crate) fn open_ground(
        &self,
        i: Id,
        here: Id,
        ahead: &[Id],
        load: Option<&'static str>,
    ) -> Option<OpenGround> {
        let needs_path = self.s.data.people[i].needs_step_free_path;
        let mut best: Option<OpenGround> = None;
        for option in self.open_ground_options(i, here, ahead) {
            if option.minutes * 100 > option.road * WORTH_PCT {
                continue;
            }
            let option = OpenGround {
                unwise: load
                    .or(needs_path.then_some("uneven ground makes the shortcut harder to walk"))
                    .or_else(|| {
                        if !self.crossing_exposed_for(option.crossing, 0) {
                            Some("the tide covers the crossing")
                        } else if !self.crossing_exposed_for(option.crossing, option.minutes) {
                            Some("the rising tide leaves too little time to cross")
                        } else {
                            None
                        }
                    })
                    .or_else(|| self.open_ground_hazard(option.crossing)),
                ..option
            };
            let rank = |o: &OpenGround| (o.unwise.is_none(), o.road.saturating_sub(o.minutes));
            if best.as_ref().is_none_or(|b| rank(&option) > rank(b)) {
                best = Some(option);
            }
        }
        best
    }

    /// The steps a walker takes from `from` to `to`: the permitted route,
    /// with any stretch they would sensibly cut across open ground replaced
    /// by the line. `None` when the rules of entry leave no route.
    pub(crate) fn hops(
        &self,
        i: Id,
        from: Id,
        to: Id,
        load: Option<&'static str>,
    ) -> Option<Vec<Hop>> {
        // The room half of the access answer; closures are met at departure.
        let act = self
            .agents
            .get(i)
            .and_then(|a| a.plan.as_ref())
            .map(|p| p.act);
        let path = self.resident_route(i, from, to, act).ok()?;
        let mut out = Vec::with_capacity(path.len());
        let (mut at, mut k) = (from, 0);
        while k < path.len() {
            match self
                .open_ground(i, at, &path[k..], load)
                .filter(|o| o.unwise.is_none())
            {
                Some(o) => {
                    out.push(Hop {
                        to: o.to,
                        crossing: Some(o.crossing),
                    });
                    k += o.skip + 1;
                    at = o.to;
                }
                None => {
                    out.push(Hop {
                        to: path[k],
                        crossing: None,
                    });
                    at = path[k];
                    k += 1;
                }
            }
        }
        Some(out)
    }

    /// Unpaced minutes for one step from `from`.
    pub(crate) fn hop_minutes(&self, i: Id, from: Id, hop: Hop) -> Minute {
        match hop.crossing {
            Some(c) => self.crossing_minutes(c, from),
            None => {
                let minutes = self.leg_minutes(from, hop.to);
                if self.s.data.people[i].needs_step_free_path
                    && self.travel_mode(i, from, hop.to) == crate::Mode::Foot
                    && self.s.data.ferry_between(from, hop.to).is_none()
                {
                    minutes + minutes.div_ceil(4)
                } else {
                    minutes
                }
            }
        }
    }

    /// The rooms a resident would pass through from `from` to `to` if they
    /// set out now, open ground included.
    pub fn planned_route(&self, i: Id, from: Id, to: Id) -> Option<Vec<Id>> {
        let act = self.agents.get(i)?.plan.as_ref().map(|p| p.act);
        let hops = self.hops(i, from, to, self.load_reason(i, act))?;
        Some(hops.into_iter().map(|h| h.to).collect())
    }

    /// The open-ground line a traveller is walking now, if any.
    pub fn crossing_walked(&self, i: Id) -> Option<Id> {
        self.agents.get(i).filter(|a| a.act == Travel)?.crossing
    }

    /// Tread every section of an open-ground line, as one pass.
    pub(crate) fn tread_crossing(&mut self, c: Id) {
        let ids = self.s.data.crossings()[c].segments.clone();
        self.tread(ids);
    }

    /// What open ground meant to walking departures so far this run.
    pub fn open_ground_tally(&self) -> &OpenGroundTally {
        &self.open_ground_tally
    }

    /// Count one walking departure from `here` along `ahead`: across the line
    /// `crossing`, kept to the route over `open`, or with no line worth
    /// weighing, and if so whether one rejoins the route but is too slow.
    pub(crate) fn count_open_ground(
        &mut self,
        i: Id,
        here: Id,
        ahead: &[Id],
        crossing: Option<Id>,
        open: Option<OpenGround>,
    ) {
        if crossing.is_some() {
            self.open_ground_tally.chosen += 1;
            return;
        }
        if open.is_some() {
            self.open_ground_tally.ruled_out += 1;
            return;
        }
        let options = self.open_ground_options(i, here, ahead);
        // Closest to winning: the smallest share of the route's minutes.
        let Some(o) = options
            .into_iter()
            .min_by_key(|o| o.minutes * 1000 / o.road.max(1))
        else {
            self.open_ground_tally.no_line += 1;
            return;
        };
        let now = self.s.clock.now;
        let miss = OpenGroundMiss {
            person: i,
            crossing: o.crossing,
            from: here,
            to: o.to,
            minutes: o.minutes,
            road: o.road,
            tread: self.s.data.crossings()[o.crossing]
                .segments
                .first()
                .map_or(0, |&id| self.s.surfaces[id].tread),
            minute: now,
            weather: self.weather(),
            rain_mm: geography::rain_mm(self.s.seed, now / 1440),
        };
        let share = |m: &OpenGroundMiss| m.minutes * 1000 / m.road.max(1);
        let tally = &mut self.open_ground_tally;
        tally.slower += 1;
        match tally
            .misses
            .iter_mut()
            .find(|m| m.crossing == miss.crossing && m.from == miss.from)
        {
            Some(m) if share(&miss) < share(&*m) => *m = miss,
            Some(_) => {}
            None => tally.misses.push(miss),
        }
        tally.misses.sort_by_key(share);
        tally.misses.truncate(MISSES);
    }

    /// Tell what the walker made of the open ground at departure: struck out
    /// across it, or kept to the route and why.
    pub(crate) fn note_open_ground(&mut self, i: Id, here: Id, o: OpenGround) {
        if self.agents.is_empty() {
            return;
        }
        let d = &self.s.data;
        let name = &d.people[i].name;
        let (from, to) = (&d.rooms[here].name, &d.rooms[o.to].name);
        let first = d.crossings()[o.crossing]
            .segments
            .first()
            .map(|&id| self.s.surfaces[id]);
        let (kind, detail) = match o.unwise {
            None => {
                let line = match first {
                    Some(s) if s.passes == 0 => " Nobody has walked that line before.",
                    Some(s) if s.tread >= TREAD_MAX => " The line is worn into a desire path.",
                    Some(s) if s.tread >= 20 => " A faint path shows where others went.",
                    _ => "",
                };
                let ground = if d.crossings()[o.crossing].tidal_sill.is_some() {
                    "the exposed tidal crossing"
                } else {
                    "open ground"
                };
                (
                    "open-ground",
                    format!(
                        "{name} leaves the route at {from} and cuts across {ground} to {to}: {} min instead of {} by the route.{line}",
                        o.minutes, o.road
                    ),
                )
            }
            Some(why) => (
                "kept-to-route",
                format!(
                    "{name} keeps to the route from {from} to {to}: {why}, though open ground would save {} min.",
                    o.road.saturating_sub(o.minutes)
                ),
            ),
        };
        self.log(
            i,
            "route",
            kind,
            None,
            detail,
            Payload::Crossing {
                crossing: o.crossing,
                from: here,
                to: o.to,
                minutes: o.minutes,
                road_minutes: o.road,
                taken: o.unwise.is_none(),
            },
            vec![],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first minute from `start`, in three-hour steps, whose weather
    /// `keep` accepts.
    fn minute_where(sim: &Sim, start: Minute, keep: impl Fn(&Sim, Minute) -> bool) -> Minute {
        (0..2000)
            .map(|k| start + k * 180 + 60)
            .find(|&t| keep(sim, t))
            .expect("such weather comes within the year")
    }

    fn calm(sim: &Sim, t: Minute) -> bool {
        let w = sim.weather_at(t);
        !w.fog
            && w.wind_kmh < 50
            && !w.precip
            && w.celsius > 0
            && geography::rain_mm(sim.s.seed, t / 1440) < 5
    }

    fn foggy(sim: &Sim, t: Minute) -> bool {
        sim.weather_at(t).fog
    }

    /// A resident with a permitted route over a crossing, and the route.
    fn walker(sim: &Sim, c: Id) -> (Id, Id, Id, Vec<Id>) {
        let d = &sim.s.data;
        let x = &d.crossings()[c];
        for (from, to) in [(x.a, x.b), (x.b, x.a)] {
            for p in d.people.iter().filter(|p| p.machine.is_none()) {
                if let Some(path) = d.route_for(p.id, from, to) {
                    return (p.id, from, to, path);
                }
            }
        }
        panic!("nobody may walk either end of crossing {c}");
    }

    /// Put a resident at `room`, idle, at minute `t`.
    fn stand(sim: &mut Sim, i: Id, room: Id, t: Minute) {
        let old = sim.get(i).room;
        sim.present[old].remove(&i);
        sim.present[room].insert(i);
        let end = sim.get(i).end;
        sim.s.clock.queue.remove(&(end, i));
        sim.s.clock.now = t;
        let a = sim.edit(i);
        a.room = room;
        a.target = room;
        a.act = Act::Wait;
        a.start = t;
        a.end = t;
        a.plan = None;
        a.carried = None;
        a.order = None;
        a.hunt_cargo = None;
        a.crossing = None;
    }

    fn outing(to: Id) -> Plan {
        Plan {
            why: None,
            act: Act::Personal,
            to,
            packed: None,
            peer: None,
            score: 0,
            errand: None,
            chore: None,
            visit: None,
        }
    }

    #[test]
    fn crossings_avoid_water_cliffs_and_walls() {
        let sim = Sim::new(42, VILLAGE);
        let d = &sim.s.data;
        assert!(
            !d.crossings().is_empty(),
            "the island has at least one line across open ground"
        );
        let ground = Ground::new(42, d);
        let barriers = Barriers::new(42, &ground, d);
        for (c, x) in d.crossings().iter().enumerate() {
            let (ra, rb) = (&d.rooms[x.a], &d.rooms[x.b]);
            assert!(ra.outdoor && rb.outdoor, "crossing {c} joins open places");
            assert_eq!(ra.rule(), Entry::Public);
            assert_eq!(rb.rule(), Entry::Public);
            assert!(x.steepest <= CLIFF_GRADE);
            let leg = d.crossing_leg(c, x.a).points();
            let last = leg.len() - 2;
            for (k, w) in leg.windows(2).enumerate() {
                if k == last {
                    continue;
                }
                assert_eq!(
                    barriers.barrier_above(
                        w[0],
                        w[1],
                        k != 0,
                        if x.tidal_sill.is_some() {
                            crate::geography::ground::SEA_LEVEL - 0.2
                        } else {
                            0.
                        }
                    ),
                    None,
                    "crossing {c} from {} to {} meets a barrier at {:?}",
                    ra.name,
                    rb.name,
                    w[1]
                );
            }
            // Every crossing is a real shortcut on its own ground.
            let route = d.route_ground(x.a, x.b).expect("a walking route exists");
            let (m, _) = measure(leg);
            assert!(
                m < measure(&route).0,
                "crossing {c} is shorter than the route"
            );
        }
        // The sea between Lantern Bay and Kittiwake is never walked.
        let key = |k: &str| d.rooms.iter().position(|r| r.key == k).unwrap();
        let (bay, kitt) = (key("bay-strand"), key("kitt-strand"));
        assert!(d.crossing_between(bay, kitt).is_none());
        let (a, b) = (&d.rooms[bay], &d.rooms[kitt]);
        assert!(
            barriers
                .lay([a.x, a.y, a.z], &[], [b.x, b.y, b.z], false)
                .is_none(),
            "a line from the Lantern strand to Kittiwake crosses the sea"
        );
    }

    #[test]
    fn walker_cuts_across_in_fair_weather_and_keeps_to_the_route_in_fog_or_laden() {
        let mut sim = Sim::new(42, VILLAGE);
        let (i, from, to, path) = walker(&sim, 0);
        let fair = minute_where(&sim, 1440 * 30, calm);
        stand(&mut sim, i, from, fair);
        let open = sim
            .open_ground(i, from, &path, None)
            .expect("in fair weather the line saves enough to take");
        assert_eq!(open.unwise, None);
        assert!(open.to == to || path.contains(&open.to));
        let (c, to) = (open.crossing, open.to);
        let path = sim.s.data.route_for(i, from, to).unwrap();
        let estimate = sim.travel_minutes(i, from, to);
        assert_eq!(estimate, open.minutes, "the estimate is the walk across");
        sim.run_plan(i, outing(to));
        let a = sim.get(i).clone();
        assert_eq!((a.act, a.room, a.target), (Act::Travel, from, to));
        assert_eq!(a.crossing, Some(c));
        assert_eq!(a.end - a.start, estimate, "the walk takes what was planned");
        assert!(
            sim.s
                .events
                .iter()
                .any(|e| e.actor == i && e.system == "route" && e.kind == "open-ground")
        );
        // Halfway, they stand on the line itself, not on the route.
        // Whole minutes: an odd walk's halfway minute is just short of 0.5,
        // so compare with the line at that exact fraction.
        sim.s.clock.now = (a.start + a.end) / 2;
        let half = (sim.s.clock.now - a.start) as f64 / (a.end - a.start) as f64;
        assert!(half > 0.3 && half <= 0.5, "halfway is {half}");
        let here = sim.position(i).xyz;
        let mid = sim.s.data.crossing_leg(c, from).sample(half).0;
        assert!(
            flat(here, mid) < 1e-6,
            "{here:?} is off the line at {mid:?}"
        );
        // Arriving treads the line like any trail.
        let first = sim.s.data.crossings()[c].segments[0];
        let before = sim.s.surfaces[first].passes;
        let tread = sim.s.surfaces[first].tread;
        sim.s.clock.now = a.end;
        sim.s.clock.queue.remove(&(a.end, i));
        sim.finish(i);
        assert_eq!(sim.get(i).room, to);
        assert_eq!(sim.s.surfaces[first].passes, before + 1);
        assert!(sim.s.surfaces[first].tread > tread);

        // The same walk in fog keeps to the route.
        let mut sim = Sim::new(42, VILLAGE);
        let murk = minute_where(&sim, 1440 * 30, foggy);
        stand(&mut sim, i, from, murk);
        let kept = sim.open_ground(i, from, &path, None);
        if let Some(o) = kept {
            assert_eq!(o.unwise, Some("fog hides the way across the open ground"));
        }
        let estimate = sim.travel_minutes(i, from, to);
        sim.run_plan(i, outing(to));
        let a = sim.get(i);
        assert_eq!((a.act, a.target, a.crossing), (Act::Travel, path[0], None));
        let road: Minute = {
            let mut at = from;
            path.iter()
                .map(|&n| {
                    let m = sim.paced_minutes(i, sim.leg_minutes(at, n));
                    at = n;
                    m
                })
                .sum()
        };
        assert_eq!(estimate, road, "in fog the plan is the route's time");
        let shortcut_before = sim.s.surfaces[first].passes;
        let end = a.end;
        sim.s.clock.now = end;
        sim.s.clock.queue.remove(&(end, i));
        sim.finish(i);
        assert_eq!(sim.get(i).room, path[0]);
        assert_eq!(sim.s.surfaces[first].passes, shortcut_before);

        // And in fair weather, a load keeps them to the route too.
        let mut sim = Sim::new(42, VILLAGE);
        stand(&mut sim, i, from, fair);
        let laden = sim.hops(i, from, to, Some("a heavy load is safer on the trail"));
        assert!(laden.unwrap().iter().all(|h| h.crossing.is_none()));
        let o = sim
            .open_ground(i, from, &path, Some("a heavy load is safer on the trail"))
            .unwrap();
        assert!(o.unwise.is_some());
        assert!(sim.load_reason(i, Some(Act::Fetch)).is_some());
        // Machines never take the line.
        let machine = sim
            .s
            .data
            .people
            .iter()
            .find(|p| p.machine.is_some())
            .map(|p| p.id);
        if let Some(m) = machine {
            assert!(sim.load_reason(m, None).is_some());
        }
    }

    #[test]
    fn crowd_at_shortcut_landing_sends_walker_along_the_permitted_route() {
        let mut sim = Sim::new(42, VILLAGE);
        let (i, from, _, path) = walker(&sim, 0);
        let fair = minute_where(&sim, 1440 * 30, calm);
        stand(&mut sim, i, from, fair);
        let shortcut = sim.open_ground(i, from, &path, None).unwrap();
        assert!(shortcut.unwise.is_none());
        let to = shortcut.to;
        let next = path[0];
        assert_ne!(next, to);
        assert_eq!(
            sim.access(i, from, to, Some(Act::Personal))
                .unwrap()
                .next_room(),
            Some(to)
        );
        sim.s.data.rooms[to].capacity = sim.present[to].len() + sim.reserved[to];
        sim.run_plan(i, outing(to));
        let a = sim.get(i);
        assert_eq!((a.act, a.room, a.target), (Act::Travel, from, next));
        assert!(a.crossing.is_none() && a.crowd_wait.is_none());
        assert_eq!(
            sim.access(i, from, to, Some(Act::Personal))
                .unwrap()
                .next_room(),
            Some(to)
        );
    }

    /// Residents whose daily walk between home and work passes both ends of
    /// line `c`.
    fn commuters(sim: &Sim, c: Id) -> usize {
        let d = &sim.s.data;
        let x = &d.crossings()[c];
        d.people
            .iter()
            .filter(|p| p.machine.is_none() && p.home != p.job)
            .filter_map(|p| d.tree_walk(p.home, p.job))
            .filter(|w| w.contains(&x.a) && w.contains(&x.b))
            .count()
    }

    #[test]
    fn lines_on_daily_walks_are_surveyed_before_dead_ends() {
        let sim = Sim::new(42, VILLAGE);
        let walked: Vec<bool> = (0..sim.s.data.crossings().len())
            .map(|c| commuters(&sim, c) > 0)
            .collect();
        assert!(
            walked.first() == Some(&true),
            "at least one line lies on somebody's daily walk: {walked:?}"
        );
        assert!(
            walked.windows(2).all(|w| w[0] || !w[1]),
            "walked lines come before the rest: {walked:?}"
        );
        // The room-tree walk runs end to end through the places between.
        let d = &sim.s.data;
        let x = &d.crossings()[0];
        let w = d.tree_walk(x.a, x.b).unwrap();
        assert_eq!((w[0], *w.last().unwrap()), (x.a, x.b));
        assert!(w.len() >= 3, "a line skips at least one place of the route");
    }

    #[test]
    fn ordinary_tidal_crossing_has_passage_and_detours() {
        let mut sim = Sim::new(42, crate::ISLAND);
        let crossing = sim
            .s
            .data
            .crossings()
            .iter()
            .position(|c| c.tidal_sill.is_some())
            .expect("seed 42 has a surveyed tidal shortcut on a commute");
        let mut passed = std::collections::BTreeSet::new();
        let mut detoured = std::collections::BTreeSet::new();
        let mut last = 0;
        let end = sim.s.clock.now + 30 * 1440;
        while sim.s.clock.now < end {
            sim.advance(sim.s.clock.now + 60);
            for e in sim.s.events.iter().filter(|e| e.id > last) {
                if let Payload::Crossing {
                    crossing: c,
                    from,
                    to,
                    taken,
                    ..
                } = e.payload
                    && c == crossing
                {
                    let trip = (e.actor, from, to);
                    if taken {
                        passed.insert(trip);
                        eprintln!("minute {}: {}", e.time, e.detail);
                    } else if e.detail.contains("the tide covers the crossing")
                        || e.detail
                            .contains("the rising tide leaves too little time to cross")
                    {
                        detoured.insert(trip);
                        eprintln!("minute {}: {}", e.time, e.detail);
                    }
                }
            }
            last = sim.s.events.back().map_or(last, |e| e.id);
            if passed.intersection(&detoured).count() >= 2 {
                return;
            }
        }
        panic!("expected two matched ordinary trips; crossed {passed:?}, detoured {detoured:?}");
    }

    /// Six ordinary days on seed 42 and one other seed: every walking
    /// departure is sorted into no line on the way, a line that loses on time,
    /// a line weather or a load rules out, and a line walked, with the nearest
    /// misses printed with both times and the weather. On seed 42 someone's
    /// ordinary walk to or from work cuts across open ground.
    #[test]
    fn ordinary_week_walkers_meet_and_take_open_ground() {
        for seed in [42, 7] {
            let mut sim = Sim::new(seed, VILLAGE);
            let end = sim.s.clock.now + 1440 * 6;
            sim.advance(end);
            let t = sim.open_ground_tally().clone();
            let d = &sim.s.data;
            eprintln!(
                "seed {seed}: departures on foot: no line {}, slower {}, ruled out {}, chosen {}",
                t.no_line, t.slower, t.ruled_out, t.chosen
            );
            for (c, x) in d.crossings().iter().enumerate() {
                let s = x.segments.first().map(|&id| sim.s.surfaces[id]);
                eprintln!(
                    "  line {c}: {} <-> {}, commuters {}, tread {:?} passes {:?}",
                    d.rooms[x.a].name,
                    d.rooms[x.b].name,
                    commuters(&sim, c),
                    s.map(|s| s.tread),
                    s.map(|s| s.passes)
                );
            }
            for m in &t.misses {
                eprintln!(
                    "  miss: {} at {} for {} by line {}: {} min across, {} by the route, tread {}, day {} {:02}:{:02}, {:?}, rain {} mm",
                    d.people[m.person].name,
                    d.rooms[m.from].name,
                    d.rooms[m.to].name,
                    m.crossing,
                    m.minutes,
                    m.road,
                    m.tread,
                    m.minute / 1440,
                    m.minute % 1440 / 60,
                    m.minute % 60,
                    m.weather,
                    m.rain_mm
                );
            }
            if seed == 42 {
                assert!(
                    t.chosen > 0,
                    "an ordinary week on seed 42 has someone cut across open ground"
                );
            }
        }
    }

    #[test]
    fn crossings_survive_a_save_and_restore() {
        let sim = Sim::new(42, VILLAGE);
        let (state, agents) = sim.snapshot();
        let copy = Sim::restore(state, agents).unwrap();
        assert_eq!(copy.s.data.crossings, sim.s.data.crossings);
        assert_eq!(copy.s.data.crossings().len(), sim.s.data.crossings().len());
        assert_eq!(copy.s.surfaces.len(), copy.s.data.streets().len());
    }
}
