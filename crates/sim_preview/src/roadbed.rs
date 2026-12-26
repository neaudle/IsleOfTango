//! The island's roads as one built thing. Every street, regional road, track
//! and footpath is gathered into one network and laid once:
//!
//! - a road or track is a graded bed of gravel: level across (a little
//!   cross fall on a hillside), smoothed along its length, never below the
//!   ground it crosses, with a shoulder and a batter running down to the turf;
//! - where beds meet they share one flat pad at one height, so nothing
//!   overlaps at two levels;
//! - a footpath is trodden earth draped on the ground, widening with tread.
//!
//! The same bed answers `hit` and `ground`, so what is drawn is what the
//! delivery bot, the trucks and people's feet stand on. `road.wgsl` draws the
//! surface: stones, wheel ruts, a grown-over crown on tracks and ragged edges.
use crate::Feed;
use crate::scene::{Footprint, color, world};
use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::math::DVec2;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialPlugin};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};

/// Top of the gravel above the highest ground under the carriageway.
pub const CROWN: f32 = 0.10;
/// The shoulder falls this far from the gravel's edge to its own.
const DROP: f32 = 0.07;
/// Fall of the batter below the shoulder, metres per metre.
const BATTER: f32 = 0.55;
/// Steepest cross fall a bed takes from the hillside before it builds up.
const MAX_TILT: f64 = 0.06;
/// Farthest a batter runs out looking for the ground.
const MAX_FOOT: f32 = 9.;
/// Extra metres kept clear around a house wall.
const WALL_MARGIN: f32 = 1.5;
/// Camera span beyond which the far ribbons of `terrain.rs` take over.
pub const FAR_SPAN: f32 = 1200.;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// A gravel carriageway with shoulders.
    Road,
    /// A two-rut vehicle track with a grown-over crown.
    Track,
    /// A footpath worn into the turf.
    Path,
}

impl Kind {
    fn shoulder(self) -> f32 {
        match self {
            Kind::Road => 0.7,
            Kind::Track => 0.35,
            Kind::Path => 0.,
        }
    }
    fn crown(self) -> f32 {
        match self {
            Kind::Road => CROWN,
            Kind::Track => 0.05,
            Kind::Path => 0.035,
        }
    }
    /// The code the shader reads in the vertex colour's alpha.
    fn code(self) -> f32 {
        match self {
            Kind::Road => 1.,
            Kind::Track => 0.66,
            Kind::Path => 0.33,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Station {
    p: DVec2,
    /// Unit normal to the left of travel.
    n: DVec2,
    /// A bed: top of the gravel on the centreline. A path: the ground there.
    top: f32,
    /// A bed: rise per metre along `n`.
    tilt: f32,
    /// A path: ground rise per metre of offset on the `+n` and `-n` sides.
    slope: [f32; 2],
    /// Half the gravel's width here (a dead end narrows).
    half: f32,
    /// Batter on the `+n` and `-n` sides: metres beyond the shoulder to its
    /// foot, and the foot's height.
    foot: [(f32, f32); 2],
}

pub struct Way {
    pub kind: Kind,
    st: Vec<Station>,
    /// Street sections whose wear or tread this surface shows.
    streets: Vec<usize>,
    /// A surveyed open-ground line: nothing to see until feet wear it in.
    crossing: bool,
    /// Tint of a regional way, which no street section wears.
    fixed: Option<u32>,
}

struct Pad {
    c: DVec2,
    r: f32,
    y: f32,
    streets: Vec<usize>,
    /// Batter foot (metres beyond the shoulder, height) round the rim.
    foot: Vec<(f32, f32)>,
}
const PAD_SIDES: usize = 24;

/// What the bed is at a point.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    /// Height of the built surface.
    pub y: f32,
    pub kind: Kind,
    /// Metres outside the gravel's edge; negative on the gravel.
    pub edge: f32,
}

type Cell = (i32, i32);
const CELL: f64 = 8.;

#[derive(Default)]
pub struct RoadBed {
    ways: Vec<Way>,
    pads: Vec<Pad>,
    segments: HashMap<Cell, Vec<(u32, u32)>>,
    rounds: HashMap<Cell, Vec<u32>>,
}

type Key = (i64, i64);
fn key(x: f64, z: f64) -> Key {
    ((x * 4.).round() as i64, (z * 4.).round() as i64)
}

/// One stretch of the network before it is laid.
struct Line {
    /// x, z and the deck height the island gives it over water.
    pts: Vec<[f64; 3]>,
    kind: Kind,
    half: f64,
    streets: Vec<usize>,
    crossing: bool,
    /// The junction each end runs into, if it reaches one whole.
    pin: [Option<Key>; 2],
    /// A road that stops at a door narrows to a drive.
    taper: [bool; 2],
    /// Regional ways are cut where they would run through a building.
    clip: bool,
    fixed: Option<u32>,
}

struct Node {
    p: DVec2,
    deck: f64,
    /// Bed ends meeting here: direction leaving the node and half width.
    ends: Vec<(DVec2, f64)>,
    streets: Vec<usize>,
    turnaround: bool,
    r: f32,
    h: f32,
}

/// Gravel tint of a road at this wear: grey-brown, darker as it wears.
fn road_tint(wear: u8) -> u32 {
    if wear >= 55 {
        0x7f776a
    } else if wear >= 30 {
        0x8b8273
    } else {
        0x9a8f7c
    }
}

/// A footpath is dusty soil, darker where it is trodden often.
fn trail_tint(tread: u8) -> u32 {
    if tread >= 65 {
        0x7b6e5b
    } else if tread >= 20 {
        0x8a7b63
    } else {
        0x9a8a6d
    }
}

fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn clearance(p: DVec2, f: &Footprint) -> f32 {
    let l = Quat::from_rotation_y(-f.yaw) * (Vec3::new(p.x as f32, 0., p.y as f32) - f.centre.with_y(0.));
    let dx = (l.x.abs() - f.half.x).max(0.);
    let dz = (l.z.abs() - f.half.y).max(0.);
    dx.hypot(dz)
}

/// Rounds each corner of a regional line, keeping within a metre or so of
/// the surveyed line that people walk.
fn fillet(pts: &[[f64; 3]]) -> Vec<[f64; 3]> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let v = |p: [f64; 3]| DVec2::new(p[0], p[1]);
    let mut out = vec![pts[0]];
    for k in 1..pts.len() - 1 {
        let (a, b, c) = (pts[k - 1], pts[k], pts[k + 1]);
        let (d1, d2) = (v(b) - v(a), v(c) - v(b));
        let (l1, l2) = (d1.length(), d2.length());
        if l1 < 1e-6 || l2 < 1e-6 {
            continue;
        }
        let turn = (d1 / l1).angle_to(d2 / l2).abs();
        if turn < 0.03 {
            out.push(b);
            continue;
        }
        let stray = 1. / (turn / 2.).cos().max(0.2) - 1.;
        let radius = (1.2 / stray).min(40.);
        let reach = (radius * (turn / 2.).tan()).min(l1 * 0.45).min(l2 * 0.45);
        let lerp = |p: [f64; 3], q: [f64; 3], t: f64| [0, 1, 2].map(|i| p[i] + (q[i] - p[i]) * t);
        let (from, to) = (lerp(b, a, reach / l1), lerp(b, c, reach / l2));
        const N: usize = 8;
        for i in 0..=N {
            let t = i as f64 / N as f64;
            let (m, n) = (lerp(from, b, t), lerp(b, to, t));
            out.push(lerp(m, n, t));
        }
    }
    out.push(pts[pts.len() - 1]);
    out
}

/// The line at even steps, ends kept.
fn resample(pts: &[[f64; 3]], step: f64) -> Vec<[f64; 3]> {
    let mut out = vec![pts[0]];
    for w in pts.windows(2) {
        let len = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        let n = (len / step).ceil().max(1.) as usize;
        for i in 1..=n {
            let t = i as f64 / n as f64;
            out.push([0, 1, 2].map(|a| w[0][a] + (w[1][a] - w[0][a]) * t));
        }
    }
    out
}

fn normals(pts: &[[f64; 3]]) -> Vec<DVec2> {
    let last = pts.len() - 1;
    (0..pts.len())
        .map(|k| {
            let (a, b) = (pts[k.saturating_sub(1)], pts[(k + 1).min(last)]);
            let d = DVec2::new(b[0] - a[0], b[1] - a[1]).normalize_or_zero();
            DVec2::new(-d.y, d.x)
        })
        .collect()
}

impl RoadBed {
    /// Lays the whole network on `ground`, the surface as it is drawn.
    pub fn lay(feed: &Feed, ground: &(dyn Fn(f64, f64) -> f64 + Sync)) -> Self {
        let d = &feed.data;
        let footprints = crate::scene::ground_footprints(d);
        let streets = d.streets();
        let mut neighbours = HashMap::<Key, HashSet<Key>>::new();
        let mut road_edges = HashSet::<(Key, Key)>::new();
        let edge = |a: Key, b: Key| (a.min(b), a.max(b));
        for s in streets {
            let (a, b) = (key(s.a[0], s.a[1]), key(s.b[0], s.b[1]));
            neighbours.entry(a).or_default().insert(b);
            neighbours.entry(b).or_default().insert(a);
            if s.road {
                road_edges.insert(edge(a, b));
            }
        }
        let open_air: HashSet<Key> = d
            .rooms
            .iter()
            .enumerate()
            .filter(|(_, r)| r.building == "outside" && r.z == 0.)
            .map(|(j, _)| {
                let [x, z, _] = d.anchor(j);
                key(x, z)
            })
            .collect();

        // Regional routes, indexed so a trail section lying on one is not
        // laid twice.
        let mut route_cells = HashMap::<Cell, Vec<(DVec2, DVec2)>>::new();
        for r in &feed.network.routes {
            for w in r.points.windows(2) {
                let (a, b) = (DVec2::new(w[0][0], w[0][1]), DVec2::new(w[1][0], w[1][1]));
                let n = (a.distance(b) / 32.).ceil().max(1.) as usize;
                for i in 0..=n {
                    let p = a.lerp(b, i as f64 / n as f64);
                    let c = ((p.x / 64.).floor() as i32, (p.y / 64.).floor() as i32);
                    for dx in -1..=1 {
                        for dz in -1..=1 {
                            let list = route_cells.entry((c.0 + dx, c.1 + dz)).or_default();
                            if list.last() != Some(&(a, b)) {
                                list.push((a, b));
                            }
                        }
                    }
                }
            }
        }
        let on_route = |x: f64, z: f64| {
            let q = DVec2::new(x, z);
            route_cells
                .get(&((x / 64.).floor() as i32, (z / 64.).floor() as i32))
                .is_some_and(|list| {
                    list.iter().any(|(a, b)| {
                        let ab = *b - *a;
                        let t = ((q - *a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0., 1.);
                        (*a + ab * t).distance(q) < 0.75
                    })
                })
        };

        let mut lines: Vec<Line> = vec![];
        let mut laid = HashMap::<(Key, Key, bool, Option<usize>), Vec<usize>>::new();
        for (id, s) in streets.iter().enumerate() {
            let crossing = d.crossing_of_section(id);
            let (ka, kb) = (key(s.a[0], s.a[1]), key(s.b[0], s.b[1]));
            if !s.road {
                if road_edges.contains(&edge(ka, kb)) {
                    continue;
                }
                let mid = [(s.a[0] + s.b[0]) / 2., (s.a[1] + s.b[1]) / 2.];
                if s.trail
                    && crossing.is_none()
                    && on_route(s.a[0], s.a[1])
                    && on_route(s.b[0], s.b[1])
                    && on_route(mid[0], mid[1])
                {
                    continue;
                }
            }
            let (e0, e1) = edge(ka, kb);
            if let Some(shared) = laid.get(&(e0, e1, s.road, crossing)) {
                for &l in shared {
                    lines[l].streets.push(id);
                }
                continue;
            }
            let (a, b) = (world(s.a), world(s.b));
            let mut mine = vec![];
            for (pa, pb) in crate::scene::road_strip_pieces(a, b, &footprints, WALL_MARGIN) {
                let whole = [(pa == a, ka), (pb == b, kb)];
                let pin = whole.map(|(intact, k)| intact.then_some(k));
                let taper = whole.map(|(intact, k)| {
                    s.road && intact && neighbours[&k].len() == 1 && !open_air.contains(&k)
                });
                let mut pts = [pa, pb].map(|p| [p.x as f64, p.z as f64, p.y as f64]);
                if !s.road {
                    // Footpaths run a little into each other at a corner.
                    let dir = DVec2::new(pts[1][0] - pts[0][0], pts[1][1] - pts[0][1])
                        .normalize_or_zero()
                        * 0.3;
                    if whole[0].0 {
                        pts[0][0] -= dir.x;
                        pts[0][1] -= dir.y;
                    }
                    if whole[1].0 {
                        pts[1][0] += dir.x;
                        pts[1][1] += dir.y;
                    }
                }
                mine.push(lines.len());
                lines.push(Line {
                    pts: pts.to_vec(),
                    kind: if s.road { Kind::Road } else { Kind::Path },
                    half: if s.road { 2.6 } else { 0.2 },
                    streets: vec![id],
                    crossing: crossing.is_some(),
                    pin,
                    taper,
                    clip: false,
                    fixed: None,
                });
            }
            laid.insert((e0, e1, s.road, crossing), mine);
        }

        // Regional routes, split where a road street or another route joins.
        let mut joints = HashMap::<Key, usize>::new();
        for s in streets.iter().filter(|s| s.road) {
            for p in [s.a, s.b] {
                *joints.entry(key(p[0], p[1])).or_default() += 2;
            }
        }
        for r in &feed.network.routes {
            let mut seen = HashSet::new();
            for p in &r.points {
                if seen.insert(key(p[0], p[1])) {
                    *joints.entry(key(p[0], p[1])).or_default() += 1;
                }
            }
        }
        for r in &feed.network.routes {
            use sim_core::geography::network::Class;
            let (kind, half, tint) = match r.class {
                Class::Road => (Kind::Road, 2.3, 0xa39884),
                Class::Shortcut => (Kind::Track, 1.3, 0x9a8a6d),
                Class::Track => (Kind::Track, 1.15, 0x9a8a6d),
            };
            let last = r.points.len() - 1;
            let mut start = 0;
            for i in 1..=last {
                let p = r.points[i];
                if i < last && joints.get(&key(p[0], p[1])).copied().unwrap_or(0) < 2 {
                    continue;
                }
                if i > start {
                    let (a, b) = (r.points[start], r.points[i]);
                    lines.push(Line {
                        pts: fillet(&r.points[start..=i]),
                        kind,
                        half,
                        streets: vec![],
                        crossing: false,
                        pin: [Some(key(a[0], a[1])), Some(key(b[0], b[1]))],
                        taper: [false; 2],
                        clip: true,
                        fixed: Some(tint),
                    });
                }
                start = i;
            }
        }

        // Junctions: where beds meet they share a flat pad at one height.
        let mut nodes = HashMap::<Key, Node>::new();
        for line in lines.iter().filter(|l| l.kind != Kind::Path) {
            let n = line.pts.len();
            for (end, at, next) in [(0, 0, 1), (1, n - 1, n - 2)] {
                let Some(k) = line.pin[end] else { continue };
                let (p, q) = (line.pts[at], line.pts[next]);
                let dir = DVec2::new(q[0] - p[0], q[1] - p[1]).normalize_or_zero();
                let node = nodes.entry(k).or_insert_with(|| Node {
                    p: DVec2::new(p[0], p[1]),
                    deck: p[2],
                    ends: vec![],
                    streets: vec![],
                    turnaround: false,
                    r: 0.,
                    h: 0.,
                });
                node.ends.push((dir, line.half));
                node.streets.extend(&line.streets);
                node.turnaround |= line.kind == Kind::Road
                    && !line.clip
                    && open_air.contains(&k)
                    && neighbours.get(&k).is_some_and(|n| n.len() == 1);
            }
        }
        let land = |x: f64, z: f64| ground(x, z).max(0.);
        nodes.par_iter_mut().for_each(|(_, node)| {
            let half = node.ends.iter().map(|e| e.1).fold(0., f64::max);
            let mut sharpest = std::f64::consts::PI;
            for (i, (a, _)) in node.ends.iter().enumerate() {
                for (b, _) in &node.ends[i + 1..] {
                    let angle = a.angle_to(*b).abs();
                    if angle > 0.02 {
                        sharpest = sharpest.min(angle);
                    }
                }
            }
            let mut r = if node.ends.len() == 1 {
                if node.turnaround { 7.5 } else { half }
            } else if node.ends.len() == 2 && sharpest > 2.6 {
                half
            } else {
                (half / (sharpest / 2.).tan() + 0.4).clamp(half * 1.15, 9.)
            };
            let room = footprints
                .iter()
                .map(|f| clearance(node.p, f))
                .fold(f32::INFINITY, f32::min) as f64
                - 0.6;
            r = r.min(room.max(half * 0.8));
            let relief = |r: f64| {
                let (mut lo, mut hi) = (f64::MAX, f64::MIN);
                for ring in [0., 0.35, 0.7, 1.] {
                    for k in 0..16 {
                        let v = DVec2::from_angle(k as f64 * std::f64::consts::TAU / 16.) * r * ring;
                        let h = land(node.p.x + v.x, node.p.y + v.y);
                        lo = lo.min(h);
                        hi = hi.max(h);
                    }
                }
                (lo, hi)
            };
            // A wide pad on a slope would stand out of the hill like a shelf.
            while r > half + 0.25 && {
                let (lo, hi) = relief(r);
                hi - lo > 0.5
            } {
                r -= 0.5;
            }
            node.r = r as f32;
            node.h = if ground(node.p.x, node.p.y) < 0. {
                node.deck.max(0.) as f32 + CROWN * 0.5
            } else {
                // Clear of the ground out to where the ways' edges leave it.
                relief(r.hypot(half) + 0.3).1 as f32 + CROWN
            };
        });

        let bridges = crate::crossings::bridged(feed);
        let ways: Vec<Way> = lines
            .par_iter()
            .flat_map_iter(|line| {
                let step = match line.kind {
                    Kind::Road if !line.clip => 2.,
                    Kind::Path => 2.,
                    _ => 3.,
                };
                let pts = resample(&line.pts, step);
                // A regional way stops at a wall instead of running through.
                let mut runs: Vec<(Vec<[f64; 3]>, [bool; 2])> = vec![];
                {
                    let blocked: Vec<bool> = pts
                        .iter()
                        .map(|p| {
                            let q = DVec2::new(p[0], p[1]);
                            (line.kind != Kind::Path
                                && bridges.iter().any(|(at, half)| at.distance(q) < *half))
                                || (line.clip
                                    && footprints.iter().any(|f| {
                                        (f.centre.x as f64 - q.x).abs() < 60.
                                            && (f.centre.z as f64 - q.y).abs() < 60.
                                            && clearance(q, f) < WALL_MARGIN
                                    }))
                        })
                        .collect();
                    let mut from = None;
                    for i in 0..=pts.len() {
                        let open = i < pts.len() && !blocked[i];
                        match (from, open) {
                            (None, true) => from = Some(i),
                            (Some(start), false) => {
                                if i - start >= 2 {
                                    runs.push((pts[start..i].to_vec(), [start == 0, i == pts.len()]));
                                }
                                from = None;
                            }
                            _ => {}
                        }
                    }
                }
                runs.into_iter()
                    .map(|(pts, whole)| {
                        let pin = [0, 1].map(|e| line.pin[e].filter(|_| whole[e]));
                        let st = if line.kind == Kind::Path {
                            lay_path(&pts, ground)
                        } else {
                            lay_bed(line, &pts, pin, ground, &nodes)
                        };
                        Way {
                            kind: line.kind,
                            st,
                            streets: line.streets.clone(),
                            crossing: line.crossing,
                            fixed: line.fixed,
                        }
                    })
                    .collect::<Vec<_>>()
            })
            .collect();

        let mut keys: Vec<&Key> = nodes
            .iter()
            .filter(|(_, n)| n.ends.len() > 1 || n.turnaround)
            .map(|(k, _)| k)
            .collect();
        keys.sort_unstable();
        let pads: Vec<Pad> = keys
            .into_par_iter()
            .map(|k| {
                let node = &nodes[k];
                let shoulder = Kind::Road.shoulder();
                let foot = (0..PAD_SIDES)
                    .map(|i| {
                        let v = DVec2::from_angle(i as f64 * std::f64::consts::TAU / PAD_SIDES as f64);
                        let rim = node.p + v * (node.r + shoulder) as f64;
                        if ground(node.p.x, node.p.y) < 0. {
                            return (0.05, node.h - 0.6);
                        }
                        foot_of(rim, v, node.h - DROP, ground)
                    })
                    .collect();
                let mut streets = node.streets.clone();
                streets.sort_unstable();
                streets.dedup();
                Pad {
                    c: node.p,
                    r: node.r,
                    y: node.h,
                    streets,
                    foot,
                }
            })
            .collect();

        let mut bed = RoadBed {
            ways,
            pads,
            ..default()
        };
        for (w, way) in bed.ways.iter().enumerate() {
            if way.kind == Kind::Path {
                continue;
            }
            for (i, pair) in way.st.windows(2).enumerate() {
                let reach = pair
                    .iter()
                    .map(|s| s.half + way.kind.shoulder() + s.foot[0].0.max(s.foot[1].0))
                    .fold(0., f32::max) as f64;
                let (lo, hi) = (pair[0].p.min(pair[1].p), pair[0].p.max(pair[1].p));
                for cx in ((lo.x - reach) / CELL).floor() as i32..=((hi.x + reach) / CELL).floor() as i32 {
                    for cz in ((lo.y - reach) / CELL).floor() as i32..=((hi.y + reach) / CELL).floor() as i32 {
                        bed.segments.entry((cx, cz)).or_default().push((w as u32, i as u32));
                    }
                }
            }
        }
        for (i, pad) in bed.pads.iter().enumerate() {
            let reach = (pad.r + Kind::Road.shoulder()) as f64
                + pad.foot.iter().map(|f| f.0).fold(0., f32::max) as f64;
            for cx in ((pad.c.x - reach) / CELL).floor() as i32..=((pad.c.x + reach) / CELL).floor() as i32 {
                for cz in ((pad.c.y - reach) / CELL).floor() as i32..=((pad.c.y + reach) / CELL).floor() as i32 {
                    bed.rounds.entry((cx, cz)).or_default().push(i as u32);
                }
            }
        }
        bed
    }

    /// The built surface at a point: gravel, shoulder or batter. `None` on
    /// open ground and on footpaths, which are only a mark on the turf.
    pub fn hit(&self, x: f64, z: f64) -> Option<Hit> {
        let q = DVec2::new(x, z);
        let cell = ((x / CELL).floor() as i32, (z / CELL).floor() as i32);
        let mut best: Option<Hit> = None;
        let mut take = |hit: Hit| {
            if best.is_none_or(|b| hit.y > b.y) {
                best = Some(hit);
            }
        };
        for &(w, i) in self.segments.get(&cell).into_iter().flatten() {
            let way = &self.ways[w as usize];
            let (a, b) = (&way.st[i as usize], &way.st[i as usize + 1]);
            let ab = b.p - a.p;
            let t = ((q - a.p).dot(ab) / ab.length_squared().max(1e-9)).clamp(0., 1.);
            let tf = t as f32;
            let off = q - (a.p + ab * t);
            let n = a.n.lerp(b.n, t).normalize_or_zero();
            let along = off.dot(n);
            let lateral = if t > 0. && t < 1. { along.abs() } else { off.length() } as f32;
            let side = (along < 0.) as usize;
            let half = a.half + (b.half - a.half) * tf;
            let centre = a.top + (b.top - a.top) * tf;
            let tilt = a.tilt + (b.tilt - a.tilt) * tf;
            let top = centre + tilt * along as f32;
            let edge = lateral - half;
            let shoulder = way.kind.shoulder();
            let y = if edge <= 0. {
                top
            } else if edge <= shoulder {
                top - DROP * edge / shoulder
            } else {
                let (reach, low) = (
                    a.foot[side].0 + (b.foot[side].0 - a.foot[side].0) * tf,
                    a.foot[side].1 + (b.foot[side].1 - a.foot[side].1) * tf,
                );
                let out = edge - shoulder;
                if out > reach {
                    continue;
                }
                let rim = top - DROP;
                rim + (low - rim) * out / reach.max(0.01)
            };
            take(Hit {
                y,
                kind: way.kind,
                edge,
            });
        }
        for &i in self.rounds.get(&cell).into_iter().flatten() {
            let pad = &self.pads[i as usize];
            let v = q - pad.c;
            let edge = v.length() as f32 - pad.r;
            let shoulder = Kind::Road.shoulder();
            let y = if edge <= 0. {
                pad.y
            } else if edge <= shoulder {
                pad.y - DROP * edge / shoulder
            } else {
                let turn = v.y.atan2(v.x).rem_euclid(std::f64::consts::TAU);
                let k = (turn / std::f64::consts::TAU * PAD_SIDES as f64).round() as usize % PAD_SIDES;
                let (reach, low) = pad.foot[k];
                let out = edge - shoulder;
                if out > reach {
                    continue;
                }
                let rim = pad.y - DROP;
                rim + (low - rim) * out / reach.max(0.01)
            };
            take(Hit {
                y,
                kind: Kind::Road,
                edge,
            });
        }
        best
    }

    /// The height to stand at: the bed where there is one, else `surface`.
    pub fn ground(&self, surface: f32, x: f64, z: f64) -> f32 {
        self.hit(x, z).map_or(surface, |hit| hit.y.max(surface))
    }
}

/// How far a batter runs from `rim` (height `y`) along `out` before it
/// meets the ground, and the height it is buried to there.
fn foot_of(rim: DVec2, out: DVec2, y: f32, ground: &dyn Fn(f64, f64) -> f64) -> (f32, f32) {
    let mut reach = 0.4f32;
    loop {
        let at = rim + out * reach as f64;
        let low = y - reach * BATTER;
        if ground(at.x, at.y) as f32 >= low || reach >= MAX_FOOT {
            return (reach + 0.3, low - 0.3 * BATTER);
        }
        reach += 0.5;
    }
}

fn lay_path(pts: &[[f64; 3]], ground: &dyn Fn(f64, f64) -> f64) -> Vec<Station> {
    let n = normals(pts);
    pts.iter()
        .zip(n)
        .map(|(q, n)| {
            let p = DVec2::new(q[0], q[1]);
            let g = ground(p.x, p.y);
            const REACH: f64 = 0.6;
            let slope = [1., -1.].map(|sign| {
                let at = p + n * (sign * REACH);
                let h = ground(at.x, at.y);
                if h >= 0. && g >= 0. {
                    ((h - g) / REACH) as f32
                } else {
                    0.
                }
            });
            Station {
                p,
                n,
                top: if g >= 0. { g } else { q[2].max(0.) } as f32,
                tilt: 0.,
                slope,
                half: 0.2,
                foot: [(0., 0.); 2],
            }
        })
        .collect()
}

fn lay_bed(
    line: &Line,
    pts: &[[f64; 3]],
    pin: [Option<Key>; 2],
    ground: &dyn Fn(f64, f64) -> f64,
    nodes: &HashMap<Key, Node>,
) -> Vec<Station> {
    let count = pts.len();
    let n = normals(pts);
    let crown = line.kind.crown() as f64;
    let mut arc = vec![0f64; count];
    for i in 1..count {
        arc[i] = arc[i - 1] + (pts[i][0] - pts[i - 1][0]).hypot(pts[i][1] - pts[i - 1][1]);
    }
    let total = arc[count - 1];
    let step = (total / (count - 1).max(1) as f64).max(0.5);
    let offsets = [-1., -0.5, 0., 0.5, 1.].map(|k| k * line.half);
    // What each station needs on its own: clear of the ground right across.
    let mut need = vec![0f64; count];
    let mut tilt = vec![0f64; count];
    let mut wet = vec![false; count];
    let mut under = vec![[0f64; 5]; count];
    for i in 0..count {
        let p = DVec2::new(pts[i][0], pts[i][1]);
        let centre = ground(p.x, p.y);
        if centre < 0. {
            wet[i] = true;
            need[i] = pts[i][2].max(0.) + crown * 0.5;
            continue;
        }
        let g = offsets.map(|o| ground(p.x + n[i].x * o, p.y + n[i].y * o).max(0.));
        let fall = ((g[4] - g[0]) / (2. * line.half)).clamp(-MAX_TILT, MAX_TILT);
        tilt[i] = fall;
        under[i] = g;
        need[i] = (0..5).map(|k| g[k] - fall * offsets[k]).fold(f64::MIN, f64::max) + crown;
    }
    // Along the way: fill the hollows, then ease the result.
    let k = (5. / step).round().max(1.) as usize;
    let window = |i: usize| i.saturating_sub(k)..=(i + k).min(count - 1);
    let filled: Vec<f64> = (0..count)
        .map(|i| window(i).map(|j| need[j]).fold(f64::MIN, f64::max))
        .collect();
    let mean = |v: &[f64], i: usize| {
        let w = window(i);
        let len = w.clone().count() as f64;
        w.map(|j| v[j]).sum::<f64>() / len
    };
    let mut top: Vec<f64> = (0..count).map(|i| mean(&filled, i)).collect();
    let mut fall: Vec<f64> = (0..count).map(|i| mean(&tilt, i)).collect();
    // Run level into each junction pad, then ease out to the way's own grade.
    let ends = pin.map(|k| k.and_then(|k| nodes.get(&k)));
    for i in 0..count {
        let mut pull = [0f64; 2];
        let mut inside = false;
        for (end, node) in ends.iter().enumerate() {
            let Some(node) = node else { continue };
            let s = if end == 0 { arc[i] } else { total - arc[i] };
            pull[end] = 1. - smooth(node.r as f64, node.r as f64 + 9., s);
            inside |= s <= node.r as f64;
        }
        let sum = pull[0] + pull[1];
        if sum <= 0. {
            continue;
        }
        let level = ends
            .iter()
            .zip(pull)
            .filter_map(|(node, w)| node.map(|n| n.h as f64 * w))
            .sum::<f64>()
            / sum;
        let share = pull[0].max(pull[1]);
        top[i] += (level - top[i]) * share;
        fall[i] *= 1. - share;
        if !inside && !wet[i] {
            // Still clear of the ground right across at the eased cross fall.
            let clear = (0..5)
                .map(|k| under[i][k] - fall[i] * offsets[k])
                .fold(f64::MIN, f64::max);
            top[i] = top[i].max(clear + 0.03);
        }
    }
    (0..count)
        .map(|i| {
            let p = DVec2::new(pts[i][0], pts[i][1]);
            let s = arc[i];
            let narrow = |from_end: f64, on: bool| {
                if on {
                    0.25 + 0.75 * (from_end / 12.).min(1.)
                } else {
                    1.
                }
            };
            let half = line.half * narrow(s, line.taper[0]).min(narrow(total - s, line.taper[1]));
            let shoulder = line.kind.shoulder() as f64;
            let foot = [1., -1.].map(|sign: f64| {
                let edge = sign * (half + shoulder);
                let y = (top[i] + fall[i] * edge) as f32 - DROP;
                if wet[i] {
                    return (0.05, y - 0.6);
                }
                foot_of(p + n[i] * edge, n[i] * sign, y, ground)
            });
            Station {
                p,
                n: n[i],
                top: top[i] as f32,
                tilt: fall[i] as f32,
                slope: [0.; 2],
                half: half as f32,
                foot,
            }
        })
        .collect()
}

// ---------------------------------------------------------------- drawing

#[derive(Default)]
struct Buffers {
    pos: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

impl Buffers {
    fn push(&mut self, p: DVec2, y: f32, across: f32, half: f32, col: [f32; 4]) -> u32 {
        self.pos.push([p.x as f32, y, p.y as f32]);
        self.uv.push([across, half]);
        self.col.push(col);
        self.pos.len() as u32 - 1
    }
    fn quad(&mut self, a0: u32, a1: u32, b0: u32, b1: u32) {
        self.idx.extend([a0, b0, a1, a1, b0, b1]);
    }
    fn mesh(self) -> Mesh {
        let count = self.pos.len();
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; count])
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
            .with_inserted_indices(Indices::U32(self.idx))
    }
}

fn tinted(hex: u32, code: f32) -> [f32; 4] {
    let c = color(hex).to_linear();
    [c.red, c.green, c.blue, code]
}

/// Width of a footpath for its tread, and of a surveyed line being worn in.
fn path_width(tread: u8, crossing: bool) -> f32 {
    if crossing {
        0.40 + 0.014 * tread as f32
    } else {
        0.36 + 0.026 * tread as f32
    }
}

impl RoadBed {
    fn tread(&self, way: &Way, surfaces: &[sim_core::Surface]) -> u8 {
        way.streets
            .iter()
            .filter_map(|&id| surfaces.get(id))
            .map(|s| s.tread)
            .max()
            .unwrap_or(0)
    }

    fn wear(streets: &[usize], surfaces: &[sim_core::Surface]) -> u8 {
        streets
            .iter()
            .filter_map(|&id| surfaces.get(id))
            .map(|s| s.wear)
            .max()
            .unwrap_or(0)
    }

    /// What decides how a way is drawn, so a chunk is cut again only when
    /// one of its ways would look different.
    fn look(&self, way: &Way, surfaces: &[sim_core::Surface], far: i32) -> u32 {
        match way.kind {
            Kind::Path => {
                let tread = self.tread(way, surfaces) as u32;
                (tread.div_ceil(4)) << 8 | (far.max(0) as u32 & 0xff)
            }
            _ => {
                let wear = Self::wear(&way.streets, surfaces);
                (wear >= 55) as u32 + (wear >= 30) as u32
            }
        }
    }

    fn draw_way(&self, way: &Way, surfaces: &[sim_core::Surface], far: f32, out: &mut Buffers) {
        if way.kind == Kind::Path {
            let tread = self.tread(way, surfaces);
            if way.crossing && tread == 0 {
                return;
            }
            // Far out a path is drawn wider so it still reads.
            let wide = far * if way.crossing { 0.18 } else { 0.3 };
            let half = path_width(tread, way.crossing).max(wide) / 2.;
            let col = tinted(trail_tint(tread), Kind::Path.code());
            let mut last = None;
            for s in &way.st {
                let row = [1f32, 0., -1.].map(|k| {
                    let o = k * half;
                    let slope = if k > 0. { s.slope[0] } else { -s.slope[1] };
                    out.push(
                        s.p + s.n * o as f64,
                        s.top + slope * o + Kind::Path.crown(),
                        o,
                        half,
                        col,
                    )
                });
                if let Some(prev) = last {
                    let prev: [u32; 3] = prev;
                    out.quad(prev[0], prev[1], row[0], row[1]);
                    out.quad(prev[1], prev[2], row[1], row[2]);
                }
                last = Some(row);
            }
            return;
        }
        let hex = way
            .fixed
            .unwrap_or_else(|| road_tint(Self::wear(&way.streets, surfaces)));
        let col = tinted(hex, way.kind.code());
        let shoulder = way.kind.shoulder();
        let mut last: Option<[u32; 9]> = None;
        for s in &way.st {
            let at = |o: f32| s.top + s.tilt * o;
            let mut row = [0u32; 9];
            let mut k = 0;
            for sign in [1f32, -1.] {
                let (reach, low) = s.foot[(sign < 0.) as usize];
                let rim = sign * (s.half + shoulder);
                let tuck = sign * (s.half - 0.25).max(0.);
                let cells = [
                    // Batter foot: `across` runs one unit past the shoulder.
                    (rim + sign * reach, low, sign * (s.half + shoulder + 1.)),
                    (rim, at(rim) - DROP, rim),
                    (tuck, at(tuck) - 0.03, tuck),
                    (sign * s.half, at(sign * s.half), sign * s.half),
                ];
                for (o, y, across) in cells {
                    row[k] = out.push(s.p + s.n * o as f64, y, across, s.half, col);
                    k += 1;
                }
            }
            row[8] = out.push(s.p, s.top, 0., s.half, col);
            if let Some(prev) = last {
                for (a, b) in [(0, 1), (1, 2), (3, 8), (8, 7), (6, 5), (5, 4)] {
                    out.quad(prev[a], prev[b], row[a], row[b]);
                }
            }
            last = Some(row);
        }
    }

    fn draw_pad(&self, pad: &Pad, surfaces: &[sim_core::Surface], out: &mut Buffers) {
        let col = tinted(road_tint(Self::wear(&pad.streets, surfaces)), 0.);
        let shoulder = Kind::Road.shoulder();
        // Gravel, a hair above the ways running in, so the pad is the one
        // surface seen where they meet.
        let top = pad.y + 0.015;
        let centre = out.push(pad.c, top, 0., pad.r, col);
        let rings = [
            (pad.r * 0.5, top, None),
            (pad.r, top, None),
            (pad.r - 0.25, pad.y - 0.03, None),
            (pad.r + shoulder, pad.y - DROP, None),
            (0., 0., Some(pad.r + shoulder + 1.)),
        ];
        let mut rows: Vec<Vec<u32>> = vec![];
        for (r, y, foot) in rings {
            let mut row = vec![];
            for k in 0..PAD_SIDES {
                let v = DVec2::from_angle(k as f64 * std::f64::consts::TAU / PAD_SIDES as f64);
                let (r, y, across) = match foot {
                    Some(across) => (pad.r + shoulder + pad.foot[k].0, pad.foot[k].1, across),
                    None => (r, y, r),
                };
                row.push(out.push(pad.c + v * r as f64, y, across, pad.r, col));
            }
            rows.push(row);
        }
        for k in 0..PAD_SIDES {
            let next = (k + 1) % PAD_SIDES;
            out.idx.extend([centre, rows[0][next], rows[0][k]]);
            for (inner, outer) in [(0, 1), (2, 3), (3, 4)] {
                out.quad(rows[inner][k], rows[outer][k], rows[inner][next], rows[outer][next]);
            }
        }
    }
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct RoadSurface {
    #[uniform(100)]
    pub v: Vec4,
}
impl MaterialExtension for RoadSurface {
    fn fragment_shader() -> ShaderRef {
        "embedded://sim_preview/road.wgsl".into()
    }
    // The surface cuts its own ragged edges, so it stays out of the depth
    // prepass, which would fill them in.
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}
pub type RoadMaterial = ExtendedMaterial<StandardMaterial, RoadSurface>;

/// The bed, shared with everything that stands on it.
#[derive(Resource, Clone)]
pub struct Roads(pub std::sync::Arc<RoadBed>);

/// One mesh of the network: the ways and pads of a 400 m square.
#[derive(Component)]
pub struct Chunk {
    ways: Vec<usize>,
    pads: Vec<usize>,
    look: Vec<u32>,
}
const CHUNK: f64 = 400.;

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<RoadMaterial>>,
    mut plain: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
    drawn: Res<crate::terrain::HillsideGround>,
) {
    let bed = RoadBed::lay(&feed, &|x, z| {
        crate::terrain::drawn_surface(&feed.ground, &drawn, x, z)
    });
    let material = materials.add(ExtendedMaterial {
        base: StandardMaterial {
            perceptual_roughness: 1.,
            reflectance: 0.2,
            cull_mode: None,
            double_sided: true,
            ..default()
        },
        extension: RoadSurface { v: Vec4::ZERO },
    });
    let d = &feed.data;
    if let Some((id, room)) = d.rooms.iter().enumerate().find(|(_, r)| r.key == "reach-lookout") {
        // The lookout's paved floor, fitted to the terrain triangles under it.
        let footprint = [(-1., -1.), (-1., 1.), (1., 1.), (1., -1.)].map(|(x, z)| {
            let local = Vec3::new(x * room.width as f32 / 2., 0., z * room.depth as f32 / 2.);
            (crate::scene::center(room) + crate::scene::facing(d, id) * local)
                .xz()
                .as_dvec2()
        });
        let mut positions = vec![];
        drawn.pave(&footprint, 0.12, &mut positions);
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        mesh.compute_flat_normals();
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(plain.add(color(0xcfa978))),
            Transform::default(),
            bevy::light::NotShadowCaster,
        ));
    }
    if let Some(room) = d.rooms.iter().find(|r| r.key == "bay-pier-walk") {
        // Shingle laid where the shuttle stands.
        let at = crate::scene::center(room) + crate::services::SHUTTLE_STAND_OFFSET;
        let col = tinted(crate::style::SHINGLE, 0.);
        let mut out = Buffers::default();
        let (nx, nz) = (16u32, 7u32);
        for k in 0..=nz {
            for i in 0..=nx {
                let p = DVec2::new(at.x as f64 - 8. + i as f64, at.z as f64 - 3.5 + k as f64);
                let y = crate::terrain::drawn_surface(&feed.ground, &drawn, p.x, p.y).max(0.) as f32;
                out.push(p, y + 0.07, 0., 99., col);
            }
        }
        for k in 0..nz {
            for i in 0..nx {
                let a = k * (nx + 1) + i;
                out.quad(a, a + 1, a + nx + 1, a + nx + 2);
            }
        }
        commands.spawn((
            Mesh3d(meshes.add(out.mesh())),
            MeshMaterial3d(material.clone()),
            Transform::default(),
            bevy::light::NotShadowCaster,
        ));
    }
    let mut chunks = HashMap::<Cell, (Vec<usize>, Vec<usize>)>::new();
    let cell = |p: DVec2| ((p.x / CHUNK).floor() as i32, (p.y / CHUNK).floor() as i32);
    for (i, way) in bed.ways.iter().enumerate() {
        chunks.entry(cell(way.st[way.st.len() / 2].p)).or_default().0.push(i);
    }
    for (i, pad) in bed.pads.iter().enumerate() {
        chunks.entry(cell(pad.c)).or_default().1.push(i);
    }
    let mut cells: Vec<_> = chunks.into_iter().collect();
    cells.sort_unstable_by_key(|(c, _)| *c);
    for (_, (ways, pads)) in cells {
        commands.spawn((
            Mesh3d(meshes.add(Triangle3d::default())),
            MeshMaterial3d(material.clone()),
            Transform::default(),
            Visibility::Hidden,
            bevy::light::NotShadowCaster,
            Chunk {
                ways,
                pads,
                look: vec![],
            },
        ));
    }
    let bed = std::sync::Arc::new(bed);
    let _ = feed.roads.set(bed.clone());
    commands.insert_resource(Roads(bed));
}

/// Cuts a chunk again when wear, tread or the camera's distance changes how
/// one of its ways looks.
pub fn refresh(
    feed: Res<Feed>,
    view: Res<crate::View>,
    roads: Option<Res<Roads>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut chunks: Query<(&mut Chunk, &Mesh3d, &mut Visibility)>,
) {
    let Some(roads) = roads else { return };
    let bed = &roads.0;
    let surfaces = &feed.view.surfaces;
    let far = crate::terrain::road_width(view.span.min(FAR_SPAN));
    let step = (far.max(1.).ln() / 1.12f32.ln()).round() as i32;
    let far = if far > 1. { 1.12f32.powi(step) } else { 0. };
    for (mut chunk, mesh, mut visible) in &mut chunks {
        let look: Vec<u32> = chunk
            .ways
            .iter()
            .map(|&w| bed.look(&bed.ways[w], surfaces, step))
            .chain(chunk.pads.iter().map(|&p| {
                let wear = RoadBed::wear(&bed.pads[p].streets, surfaces);
                (wear >= 55) as u32 + (wear >= 30) as u32
            }))
            .collect();
        if look == chunk.look {
            continue;
        }
        let mut out = Buffers::default();
        for &w in &chunk.ways {
            bed.draw_way(&bed.ways[w], surfaces, far, &mut out);
        }
        for &p in &chunk.pads {
            bed.draw_pad(&bed.pads[p], surfaces, &mut out);
        }
        let empty = out.idx.is_empty();
        if !empty {
            let _ = meshes.insert(mesh.0.id(), out.mesh());
        }
        visible.set_if_neq(if empty {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
        chunk.look = look;
    }
}

pub struct RoadPlugin;
impl Plugin for RoadPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "road.wgsl");
        app.add_plugins(MaterialPlugin::<RoadMaterial>::default());
    }
}

/// The height to stand at on or beside a road: the bed where it is built,
/// the plain surface elsewhere and before the bed is laid.
pub fn ground(feed: &Feed, x: f64, z: f64) -> f32 {
    let surface = crate::terrain::surface(&feed.ground, x, z) as f32;
    match feed.roads.get() {
        Some(bed) => bed.ground(surface, x, z),
        None => surface,
    }
}

/// Whether wheels here are off the made roads, on open turf.
pub fn soft(feed: &Feed, at: Vec3) -> bool {
    feed.roads.get().is_some_and(|bed| {
        bed.hit(at.x as f64, at.z as f64)
            .is_none_or(|hit| hit.edge > hit.kind.shoulder())
    })
}

/// Lifts someone walking at ground level onto the bed under them.
pub fn stand(feed: &Feed, at: Vec3) -> Vec3 {
    let Some(hit) = feed
        .roads
        .get()
        .and_then(|bed| bed.hit(at.x as f64, at.z as f64))
    else {
        return at;
    };
    if hit.y > at.y && hit.y - at.y < 1.2 {
        at.with_y(hit.y)
    } else {
        at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn laid() -> (Feed, RoadBed) {
        let feed = Feed::at(42, 740);
        let bed = RoadBed::lay(&feed, &|x, z| crate::terrain::surface(&feed.ground, x, z));
        (feed, bed)
    }

    #[test]
    fn a_road_is_built_on_the_ground_it_crosses() {
        let (feed, bed) = laid();
        let mut beds = 0;
        for way in bed.ways.iter().filter(|w| w.kind != Kind::Path) {
            beds += 1;
            for s in &way.st {
                for o in [-1f64, 0., 1.] {
                    let p = s.p + s.n * (o * s.half as f64);
                    let ground = crate::terrain::surface(&feed.ground, p.x, p.y) as f32;
                    let top = s.top + s.tilt * (o as f32 * s.half);
                    assert!(
                        // To the centimetre: both are single precision.
                        ground < 0. || top >= ground - 0.01,
                        "the bed is under the ground at {p:?}: {top} against {ground}"
                    );
                    let hit = bed.hit(p.x, p.y).expect("a road is where it was laid");
                    assert!(hit.y >= top - 0.02, "{} under its own way at {top}", hit.y);
                }
            }
        }
        assert!(beds > 20, "the village has roads, found {beds}");
    }

    #[test]
    fn ways_meet_a_junction_at_one_height() {
        let (_, bed) = laid();
        assert!(!bed.pads.is_empty());
        let mut met = 0;
        for pad in &bed.pads {
            for way in bed.ways.iter().filter(|w| w.kind != Kind::Path) {
                for s in [&way.st[0], &way.st[way.st.len() - 1]] {
                    if s.p.distance(pad.c) < 0.3 {
                        met += 1;
                        assert!(
                            (s.top - pad.y).abs() < 0.005 && s.tilt.abs() < 1e-4,
                            "a way arrives at {} where the pad is at {}",
                            s.top,
                            pad.y
                        );
                    }
                }
            }
        }
        assert!(met >= 2 * bed.pads.len().min(4));
    }

    #[test]
    fn off_the_road_is_open_ground() {
        let (feed, bed) = laid();
        let way = bed.ways.iter().find(|w| w.kind == Kind::Road && w.st.len() > 6).unwrap();
        let s = &way.st[way.st.len() / 2];
        let on = bed.hit(s.p.x, s.p.y).unwrap();
        assert!(on.edge < 0. && on.kind == Kind::Road);
        let far = s.p + s.n * 40.;
        let surface = crate::terrain::surface(&feed.ground, far.x, far.y) as f32;
        if bed.hit(far.x, far.y).is_none() {
            assert_eq!(bed.ground(surface, far.x, far.y), surface);
        }
        let beside = s.p + s.n * (s.half as f64 + 0.3);
        let shoulder = bed.hit(beside.x, beside.y).unwrap();
        assert!(shoulder.edge > 0. && shoulder.y < on.y + 0.2);
    }

    /// Prints where the island's beds stand highest out of the ground:
    /// cargo test -p sim_preview survey_the_beds -- --ignored --nocapture
    #[test]
    #[ignore]
    fn survey_the_beds() {
        let feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::ISLAND), 740);
        let began = std::time::Instant::now();
        let bed = RoadBed::lay(&feed, &|x, z| crate::terrain::surface(&feed.ground, x, z));
        println!("laid in {:?}", began.elapsed());
        let mut rows = vec![];
        let (mut stations, mut metres) = (0, [0f64; 3]);
        for (w, way) in bed.ways.iter().enumerate() {
            stations += way.st.len();
            for pair in way.st.windows(2) {
                metres[way.kind as usize] += pair[0].p.distance(pair[1].p);
            }
            if way.kind == Kind::Path {
                continue;
            }
            for s in &way.st {
                let ground = crate::terrain::surface(&feed.ground, s.p.x, s.p.y) as f32;
                rows.push((s.top - ground.max(0.), s.foot[0].0.max(s.foot[1].0), s.tilt, s.p, w, way.kind));
            }
        }
        println!(
            "{} ways, {} pads, {stations} stations; road {:.0} m, track {:.0} m, path {:.0} m",
            bed.ways.len(),
            bed.pads.len(),
            metres[0],
            metres[1],
            metres[2]
        );
        rows.sort_by(|a, b| b.0.total_cmp(&a.0));
        for r in rows.iter().step_by(rows.len() / 40) {
            println!(
                "fill {:.2} foot {:.1} tilt {:.3} at {:.0} {:.0} top {:.1} way {} {:?}",
                r.0, r.1, r.2, r.3.x, r.3.y, r.0 + crate::terrain::surface(&feed.ground, r.3.x, r.3.y).max(0.) as f32, r.4, r.5
            );
        }
        for c in feed.view.built_crossings.iter() {
            let y = crate::terrain::surface(&feed.ground, c.at.0, c.at.1);
            println!("crossing {:?} road {} span {:.1} at {:.0} {:.0} ground {:.1}", c.kind, c.road, c.span_m, c.at.0, c.at.1, y);
        }
        let mut pads: Vec<_> = bed.pads.iter().map(|p| (p.r, p.c)).collect();
        pads.sort_by(|a, b| b.0.total_cmp(&a.0));
        for p in pads.iter().take(12) {
            println!("pad r {:.1} at {:.0} {:.0}", p.0, p.1.x, p.1.y);
        }
    }
}
