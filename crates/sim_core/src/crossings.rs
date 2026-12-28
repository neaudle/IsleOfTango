//! Built crossings, everywhere on the island. Where a walked road or trail
//! meets a drawn stream, the crossing is fitted to that stream instead of the
//! water running straight over the way.
//!
//! Nothing is authored. A site is a street section that some room's approach
//! uses, crossed by a channel big enough for Preview to draw. Each site is
//! fitted from the stream's width and base depth, the angle the way meets it
//! at, and the grade of the ground either side:
//! - A shallow stream on gentle ground gets a ford: a line of stepping
//!   stones, which a wet day's spate runs over (shown, never a closure).
//! - Any other narrow stream gets a short stream bridge from bank to bank.
//! - A wide or spilling stream, or one met at a slant, gets a longer river
//!   bridge whose abutments stand back on the banks.
//!
//! The crossings are derived from the seed and the content, rebuilt the same
//! on restore and never saved.
use super::*;
use geography::ground::Ground;

/// Each abutment stands this far back from the water's edge on its bank.
const BANK_SETBACK: f64 = 1.5;
/// A span at least this long between abutments is a river bridge.
const RIVER_SPAN: f64 = 9.;
/// Deepest base flow a ford is built for, in metres: about knee deep.
const FORD_DEPTH: f64 = 0.3;
/// Steepest approach a ford is built on. A steeper bank needs a bridge, or
/// the wade would be a scramble down to the water and up the other side.
const FORD_GRADE: f64 = 0.08;
/// Ground beyond each abutment used to measure the approach grade.
const APPROACH: f64 = 25.;
/// A day with at least this much seeded rain runs over a ford's stones.
const FORD_HIGH_MM: u32 = 14;
/// Width of the stepped spillway channels, which Preview also draws at 7 m.
const SPILLWAY_WIDTH: f64 = 7.;

/// Width of the water a stream draining `cells` lattice cells carries, in
/// metres. Preview draws its stream ribbons at this width.
pub fn stream_width(cells: u32) -> f64 {
    1.2 + 0.48 * (cells as f64).sqrt().min(32.)
}

/// Depth of a stream's ordinary base flow, in metres.
fn base_depth(cells: u32) -> f64 {
    0.12 + 0.12 * (cells as f64 / 60.).sqrt()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CrossingKind {
    /// Wade across on a paved bed; closed while the water is high.
    Ford,
    /// A short deck over a narrow stream.
    StreamBridge,
    /// A long deck over a wide or spilling stream, or one met at a slant.
    RiverBridge,
}

impl CrossingKind {
    pub fn name(self) -> &'static str {
        match self {
            CrossingKind::Ford => "ford",
            CrossingKind::StreamBridge => "stream bridge",
            CrossingKind::RiverBridge => "river bridge",
        }
    }

    /// Whether a deck carries the way over the water.
    pub fn bridged(self) -> bool {
        self != CrossingKind::Ford
    }
}

/// One crossing fitted to the stream a walked section meets.
#[derive(Clone, Debug, PartialEq)]
pub struct BuiltCrossing {
    pub section: Id,
    /// Where the stream's line crosses the section's line, on the map.
    pub at: (f64, f64),
    /// Unit direction of the section, from its first end to its second.
    pub along: (f64, f64),
    /// The drained channel the stream runs along, downhill from first to second.
    pub channel: [(f64, f64); 2],
    /// Drained lattice cells above the crossing.
    pub cells: u32,
    /// Width of the water and its base-flow depth, in metres.
    pub water_m: f64,
    pub depth_m: f64,
    /// Distance between the abutments, or the length of the wade, along the way.
    pub span_m: f64,
    /// Steeper of the two approach grades, rise over run.
    pub grade: f64,
    pub kind: CrossingKind,
    /// A cart road, not a footway or trail.
    pub road: bool,
}

/// Smallest drained channel, in lattice cells, that counts as a stream. It
/// matches the size Preview draws, so a crossing is always at a stream an
/// observer can see.
use geography::STREAM_CELLS;

/// A place where a stream crosses a street section.
#[derive(Clone, Debug, PartialEq)]
pub struct StreamSite {
    pub section: Id,
    /// Where the stream crosses the section's line, on the map.
    pub at: (f64, f64),
    /// Drained lattice cells above the crossing: the stream's size.
    pub cells: u32,
}

pub(crate) fn crosses(
    a: (f64, f64),
    b: (f64, f64),
    p: (f64, f64),
    q: (f64, f64),
) -> Option<(f64, f64)> {
    let r = (b.0 - a.0, b.1 - a.1);
    let s = (q.0 - p.0, q.1 - p.1);
    let denom = r.0 * s.1 - r.1 * s.0;
    if denom.abs() < 1e-9 {
        return None;
    }
    let t = ((p.0 - a.0) * s.1 - (p.1 - a.1) * s.0) / denom;
    let u = ((p.0 - a.0) * r.1 - (p.1 - a.1) * r.0) / denom;
    ((0. ..=1.).contains(&t) && (0. ..=1.).contains(&u)).then(|| (a.0 + r.0 * t, a.1 + r.1 * t))
}

const STEPS: usize = 24;
type Point = (f64, f64);
type Course = [Point; STEPS + 1];

fn course(d: &geography::Drainage, p: Point, q: Point) -> Course {
    std::array::from_fn(|k| d.course(p, q, k as f64 / STEPS as f64))
}

// Bound the same polyline we intersect. A bend can leave the rectangle
// between its drainage nodes, and touching a segment endpoint counts.
struct Bounds {
    min: Point,
    max: Point,
}

impl Bounds {
    fn around(points: &[Point]) -> Self {
        let mut min = points[0];
        let mut max = min;
        for &(x, y) in &points[1..] {
            min = (min.0.min(x), min.1.min(y));
            max = (max.0.max(x), max.1.max(y));
        }
        Self { min, max }
    }

    fn overlaps(&self, other: &Self) -> bool {
        self.min.0 <= other.max.0
            && self.max.0 >= other.min.0
            && self.min.1 <= other.max.1
            && self.max.1 >= other.min.1
    }
}

/// Where the way `a` to `b` meets the water along its
/// winding course, the direction the water runs there and how far down the
/// channel that is, from 0 to 1.
fn meets(a: Point, b: Point, stream: &Course) -> Option<(Point, Point, f64)> {
    (0..STEPS).find_map(|k| {
        let (u, v) = (stream[k], stream[k + 1]);
        let down = (k as f64 + 0.5) / STEPS as f64;
        crosses(a, b, u, v).map(|hit| (hit, unit(v.0 - u.0, v.1 - u.1), down))
    })
}

/// Every street section that a drawn stream crosses, on this seed's ground.
fn survey(sim: &Sim) -> Vec<StreamSite> {
    let d = &sim.s.data;
    let streams: Vec<_> = sim
        .drainage
        .channels()
        .filter(|&(_, _, n)| n >= STREAM_CELLS)
        .map(|(p, q, n)| {
            let path = course(&sim.drainage, p, q);
            (Bounds::around(&path), n, path)
        })
        .collect();
    // Only a section some room's approach uses is a crossing anyone walks.
    let mut used = vec![false; d.streets().len()];
    for door in 0..d.rooms.len() {
        let hub = d.rooms[door].parent;
        if hub == door {
            continue;
        }
        for &id in d.approach(door, hub) {
            if let Some(u) = used.get_mut(id) {
                *u = true;
            }
        }
    }
    let mut sites = vec![];
    for (id, street) in d.streets().iter().enumerate() {
        if !used[id] {
            continue;
        }
        let (a, b) = ((street.a[0], street.a[1]), (street.b[0], street.b[1]));
        let section = Bounds::around(&[a, b]);
        let best = streams
            .iter()
            .filter(|(bounds, ..)| section.overlaps(bounds))
            .filter_map(|(_, n, path)| meets(a, b, path).map(|(at, ..)| (*n, at)))
            .max_by_key(|&(n, _)| n);
        if let Some((cells, at)) = best {
            sites.push(StreamSite {
                section: id,
                at,
                cells,
            });
        }
    }
    sites
}

fn unit(dx: f64, dy: f64) -> (f64, f64) {
    let len = dx.hypot(dy).max(1e-9);
    (dx / len, dy / len)
}

/// Fit a crossing to every surveyed stream site on the island.
fn plan(sim: &Sim) -> Vec<BuiltCrossing> {
    let d = &sim.s.data;
    let ground = Ground::new(sim.s.seed, d);
    let mut out: Vec<BuiltCrossing> = vec![];
    for site in sim.stream_sites() {
        // Two sections meeting on the stream's line share one crossing.
        if out
            .iter()
            .any(|c| (c.at.0 - site.at.0).hypot(c.at.1 - site.at.1) < 4.)
        {
            continue;
        }
        let street = &d.streets()[site.section];
        let (a, b) = ((street.a[0], street.a[1]), (street.b[0], street.b[1]));
        let Some((p, q, flow, down)) = sim
            .drainage
            .channels()
            .filter(|&(_, _, n)| n == site.cells)
            .find_map(|(p, q, _)| {
                meets(a, b, &course(&sim.drainage, p, q))
                    .filter(|(at, ..)| (at.0 - site.at.0).hypot(at.1 - site.at.1) < 0.5)
                    .map(|(_, flow, down)| (p, q, flow, down))
            })
        else {
            continue;
        };
        let along = unit(b.0 - a.0, b.1 - a.1);
        // A way meeting the water at a slant crosses more of it. Past about
        // 70 degrees off square a builder would turn the approach instead.
        let square = (along.0 * flow.1 - along.1 * flow.0).abs().max(0.3);
        let spill = sim.drainage.spillway(p).is_some();
        let water_m = if spill {
            SPILLWAY_WIDTH
        } else {
            sim.drainage.width_at(p, q, site.cells, down)
        };
        let depth_m = base_depth(site.cells);
        let span_m = water_m / square + 2. * BANK_SETBACK;
        let reach = span_m / 2. + APPROACH;
        let h0 = ground.height(site.at.0, site.at.1);
        let grade = [1f64, -1.]
            .into_iter()
            .map(|s| {
                let h = ground.height(
                    site.at.0 + s * along.0 * reach,
                    site.at.1 + s * along.1 * reach,
                );
                (h - h0).abs() / reach
            })
            .fold(0., f64::max);
        let kind = if !spill && depth_m <= FORD_DEPTH && grade <= FORD_GRADE {
            CrossingKind::Ford
        } else if spill || span_m >= RIVER_SPAN {
            CrossingKind::RiverBridge
        } else {
            CrossingKind::StreamBridge
        };
        out.push(BuiltCrossing {
            section: site.section,
            at: site.at,
            along,
            channel: [p, q],
            cells: site.cells,
            water_m,
            depth_m,
            span_m,
            grade,
            kind,
            road: street.road,
        });
    }
    out
}

impl Sim {
    /// The street sections a drawn stream crosses.
    pub fn stream_sites(&self) -> &[StreamSite] {
        self.stream_sites.get_or_init(|| survey(self))
    }

    /// Every crossing built on the island, in survey order.
    pub fn built_crossings(&self) -> &[BuiltCrossing] {
        self.built_crossings.get_or_init(|| plan(self))
    }

    /// The crossing built on a street section, if any.
    fn built_crossing(&self, section: Id) -> Option<&BuiltCrossing> {
        self.built_crossings().iter().find(|c| c.section == section)
    }

    /// Whether today's rain has the stream running over this ford's stones.
    pub fn ford_high(&self, section: Id) -> bool {
        self.built_crossing(section)
            .is_some_and(|c| c.kind == CrossingKind::Ford)
            && geography::rain_mm(self.s.seed, self.s.clock.now / 1440) >= FORD_HIGH_MM
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_road_ending_at_the_tip_of_a_bend_still_meets_the_stream() {
        let path = std::array::from_fn(|k| {
            let x = k as f64 - 12.;
            (x, 12. - x.abs())
        });
        let road = [(0., 18.), (0., 12.)];
        let stream = Bounds::around(&path);
        assert!(stream.overlaps(&Bounds::around(&road)));
        assert_eq!(meets(road[0], road[1], &path).unwrap().0, road[1]);
        assert!(!stream.overlaps(&Bounds::around(&[(0., 18.), (0., 12.1)])));
    }

    #[test]
    fn every_crossing_is_built_where_the_winding_water_meets_the_way() {
        let sim = Sim::new(42, VILLAGE);
        let built = sim.built_crossings();
        assert!(!built.is_empty());
        // Wherever a walked way meets a stream, something carries it over.
        for s in sim.stream_sites() {
            let near = |c: &BuiltCrossing| (c.at.0 - s.at.0).hypot(c.at.1 - s.at.1) < 4.;
            assert!(built.iter().any(near), "nothing built at {:?}", s.at);
        }
        for c in built {
            let [p, q] = c.channel;
            // The site lies on the stream's drawn course, not on the straight
            // line between its two drainage nodes.
            // Sampled finely enough for the longest reach between two nodes.
            let off = (0..=2000)
                .map(|k| {
                    let (x, y) = sim.drainage.course(p, q, f64::from(k) / 2000.);
                    (x - c.at.0).hypot(y - c.at.1)
                })
                .fold(f64::MAX, f64::min);
            let what = c.kind.name();
            assert!(off < 1., "{what} at {:?} is {off:.1} m off the water", c.at);
            // The abutments stand back from water as wide as is drawn there.
            assert!(c.span_m >= c.water_m + 2. * BANK_SETBACK - 1e-9);
            assert!(c.kind != CrossingKind::Ford || c.depth_m <= FORD_DEPTH);
        }
    }

    #[test]
    fn no_stream_runs_under_a_roof() {
        let sim = Sim::new(42, VILLAGE);
        let mut wet = vec![];
        for (p, q, cells) in sim.drainage.channels().filter(|c| c.2 >= STREAM_CELLS) {
            for k in 0..=40 {
                let t = f64::from(k) / 40.;
                let (x, y) = sim.drainage.course(p, q, t);
                let half = match sim.drainage.spillway(p) {
                    Some(_) => SPILLWAY_WIDTH,
                    None => sim.drainage.width_at(p, q, cells, t),
                } / 2.;
                for r in sim.s.data.rooms.iter().filter(|r| !r.outdoor) {
                    let (dx, dy) = ((x - r.x).abs(), (y - r.y).abs());
                    if dx < r.width / 2. + half && dy < r.depth / 2. + half && !wet.contains(&&r.key) {
                        wet.push(&r.key);
                    }
                }
            }
        }
        assert!(wet.is_empty(), "streams run through {wet:?}");
    }
}
