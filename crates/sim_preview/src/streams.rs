//! Burns and rivers. Each watercourse sweeps through the drainage lattice in
//! one continuous curve and widens with the water it gathers, from a
//! step-across burn on the moor to a river at its mouth. The water is dark
//! peat in its deep thread and tea-brown over the shallows; shingle bars lie
//! inside its bends, steep reaches break into pale riffles, and stones and
//! rushes stand along the banks. Falls and cascades interrupt steep reaches
//! at their lips and pools; standing water is clipped to the terrain.
use crate::Feed;
use bevy::asset::RenderAssetUsages;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::math::{Affine2, DVec2};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use sim_core::geography::{Drainage, Pool, Spillway};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock};

/// Drainage cells a channel must gather before it is drawn as a stream.
pub const MIN_CELLS: u32 = sim_core::geography::STREAM_CELLS;
/// Extra water width of the Reach burn, drawn to be followed from afar (metres).
const BROAD_WATER: f64 = 2.;
/// Share of a ribbon's half width over which it thins out onto the bank.
const FEATHER: f64 = 0.22;
/// Mean sea level. A river keeps its water all the way down the strand to
/// here, whatever the tide is doing.
const SEA: f64 = sim_core::geography::ground::SEA_LEVEL;
/// Seabed height down to which a river's brown water still shows, thinning
/// from the tide line, as it runs out into the sea (metres): below the
/// lowest spring tide, so a river reaches the water at any hour and stains
/// it a little way out.
const SEAWARD: f64 = SEA - 1.;
/// Metres between cross-sections of a watercourse.
const ROW: f64 = 5.;
/// Cross-sections a river may run on past its last drainage node to reach
/// the sea: half a kilometre.
const RUN_OUT: usize = 100;

const DEEP: u32 = crate::style::FRESH_WATER;
const SHALLOW: u32 = 0x5f5b3d;
const FOAM: u32 = 0xc4d0cc;
const SHINGLE: [u32; 2] = [0x857f70, 0x5f5a50];
const STONE: [u32; 2] = [0x6a665f, 0x45433f];
const RUSH: [u32; 2] = [0x9a8850, 0x4c5a30];

/// The island's drainage, whose channels every drawn course follows.
static DRAINAGE: RwLock<Option<Arc<Drainage>>> = RwLock::new(None);

/// Draw every course from this drainage from now on.
pub fn install(d: &Arc<Drainage>) {
    *DRAINAGE.write().unwrap() = Some(d.clone());
}

/// The shared centreline for water, banks, falls and crossings: the
/// drainage's own curve through its nodes (`Drainage::course`).
pub fn course(a: (f64, f64), b: (f64, f64), t: f64) -> (f64, f64) {
    match DRAINAGE.read().unwrap().as_ref() {
        Some(d) => d.course(a, b, t),
        None => sim_core::geography::plain_course(a, b, t),
    }
}

/// Width of the water at `t` along the channel `a` to `b` (metres).
fn width_at(a: (f64, f64), b: (f64, f64), cells: u32, t: f64) -> f64 {
    match DRAINAGE.read().unwrap().as_ref() {
        Some(d) => d.width_at(a, b, cells, t),
        None => width(cells),
    }
}

fn wobble(x: f64, z: f64) -> f64 {
    ((x * 0.043).sin() + (z * 0.037 + 1.3).sin() + (x * 0.011 + z * 0.017).sin()) * 0.5
}

/// A fixed scatter value in 0..1 for a place on the map.
fn hash(p: DVec2, salt: u32) -> f64 {
    let (x, z) = ((p.x * 16.).floor() as i64, (p.y * 16.).floor() as i64);
    let mut h = (x as u64)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add((z as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F))
        .wrapping_add(u64::from(salt).wrapping_mul(0x1656_67B1_9E37_79F9));
    h ^= h >> 31;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 29;
    (h >> 11) as f64 / (1u64 << 53) as f64
}

fn linear(c: u32, alpha: f32) -> [f32; 4] {
    let c = crate::style::raw(c).to_linear();
    [c.red, c.green, c.blue, alpha]
}

fn mix(a: [f32; 4], b: [f32; 4], t: f64) -> [f32; 4] {
    let t = t.clamp(0., 1.) as f32;
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
}

fn fade(lo: f64, hi: f64, x: f64) -> f64 {
    let t = ((x - lo) / (hi - lo)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// Use the same row for the water ribbon and the terrain clearance beneath it.
pub(crate) fn spillway_row(bed: &Spillway, t: f64, height: f64) -> [[f64; 3]; 2] {
    let at = |t: f64| {
        let (x, z) = bed.at(t);
        DVec2::new(x, z)
    };
    let along = (at(t + 0.02) - at(t - 0.02)).normalize_or_zero();
    let centre = at(t);
    [-1., 1.].map(|side| {
        let p = centre + DVec2::new(-along.y, along.x) * (side * SPILLWAY_WIDTH * 0.5);
        [p.x, height + 0.35, p.y]
    })
}

/// Width of the water in a cut spillway bed (metres), as the sim spans it.
const SPILLWAY_WIDTH: f64 = 7.;

/// One cross-section of a watercourse.
struct Section {
    t: f64,
    centre: DVec2,
    /// Unit vector across the flow, to the left bank looking downstream.
    across: DVec2,
    /// Curvature in 1/m: positive when the left bank is the inside of the bend.
    bend: f64,
    /// Water width here.
    width: f64,
    /// Ground height on the centreline, and the fall to the next section.
    height: f64,
    slope: f64,
    /// The level a cut bed holds the water at, where there is one. Elsewhere
    /// the water lies on the ground under each of its points.
    level: Option<f64>,
    /// Opacity of the water here: it thins out into the sea at a mouth and
    /// into the bigger water at a confluence.
    merge: f64,
}

/// What kind of reach is being laid.
#[derive(Clone, Copy)]
struct Reach<'a> {
    a: (f64, f64),
    b: (f64, f64),
    cells: u32,
    /// The cut bed this reach runs in, where the island has made one.
    bed: Option<&'a Spillway>,
    /// Added to the width all the way down.
    extra: f64,
    /// Nothing carries the water on from `b`: this is the last reach, which
    /// runs out to the sea and opens as it meets the tide.
    outlet: bool,
    /// Width of the bigger water this reach runs into as a tributary.
    joins: Option<f64>,
}

fn sections(ground: &dyn Fn(f64, f64) -> f64, r: Reach<'_>) -> Vec<Section> {
    let at = |t: f64| {
        let (x, z) = course(r.a, r.b, t.clamp(0., 1.));
        DVec2::new(x, z)
    };
    let len = at(0.).distance(at(1.)).max(1.);
    let steps = (len / ROW).ceil() as usize;
    const E: f64 = 0.012;
    let heading = |t: f64| {
        let t = t.clamp(E, 1. - E);
        (at(t + E) - at(t - E)).normalize_or_zero()
    };
    let mut out: Vec<Section> = (0..=steps)
        .map(|k| {
            let t = k as f64 / steps as f64;
            let centre = at(t);
            let d = heading(t);
            let arc = at(t + 0.05).distance(at(t - 0.05)).max(1.);
            let bend = heading(t - 0.05).perp_dot(heading(t + 0.05)) / arc;
            // A bed cut below the tide holds nothing up: from there the water
            // lies on whatever ground a settlement has made over it.
            let level = r.bed.map(|bed| bed.bed(t)).filter(|&h| h > 0.3);
            let height = level.unwrap_or_else(|| ground(centre.x, centre.y));
            Section {
                t,
                centre,
                across: DVec2::new(-d.y, d.x),
                bend,
                width: match r.bed {
                    Some(_) => SPILLWAY_WIDTH,
                    None => width_at(r.a, r.b, r.cells, t) + r.extra,
                },
                height,
                slope: 0.,
                level,
                merge: fade(SEAWARD, SEA - 0.1, height),
            }
        })
        .collect();
    // The drainage ends at its last node, which a settlement's made ground
    // can leave well short of the tide. The water runs on from there, down
    // whatever slope there is, until it is in the sea.
    if r.outlet {
        let last = out.len() - 1;
        let (mut p, mut d, width) = (out[last].centre, heading(1.), out[last].width);
        // The nearest sea, preferring the way the water is already heading.
        let sea = (1..=RUN_OUT / 4).find_map(|ring| {
            let reach = ring as f64 * ROW * 4.;
            (0..24)
                .map(|k| DVec2::from_angle(f64::from(k) / 24. * std::f64::consts::TAU))
                .filter(|way| {
                    let q = p + *way * reach;
                    ground(q.x, q.y) < -0.3
                })
                .max_by(|a, b| a.dot(d).total_cmp(&b.dot(d)))
                .map(|way| p + way * reach)
        });
        for k in 1..=if sea.is_some() { RUN_OUT } else { 0 } {
            let toward = sea.map_or(d, |q| (q - p).normalize_or(d));
            let turned = (d * 0.85 + toward * 0.15).normalize_or(d);
            let bend = d.perp_dot(turned) / ROW;
            d = turned;
            p += d * ROW;
            let height = ground(p.x, p.y);
            if height < SEAWARD {
                break;
            }
            // If it never finds the sea it sinks away into the ground.
            let sinks = 1. - fade(0.7, 1., k as f64 / RUN_OUT as f64);
            out.push(Section {
                t: 1. + k as f64,
                centre: p,
                across: DVec2::new(-d.y, d.x),
                bend,
                width,
                height,
                slope: 0.,
                level: None,
                merge: fade(SEAWARD, SEA - 0.1, height) * sinks,
            });
        }
        // A river opens out over its last strides, where it meets the tide.
        let end = out.iter().rposition(|s| s.height >= SEA + 0.3).unwrap_or(0);
        if out[end].height < SEA + 1.8 {
            for (k, s) in out.iter_mut().enumerate() {
                let to_go = end.abs_diff(k) as f64 * ROW;
                s.width *= 1. + 1.4 * (1. - fade(0., 70., to_go));
            }
        }
    }
    // The fall over some thirty metres: single rows catch every tussock.
    for k in 0..out.len() {
        let (up, down) = (k.saturating_sub(3), (k + 3).min(out.len() - 1));
        let run = ROW * (down - up).max(1) as f64;
        out[k].slope = ((out[up].height - out[down].height) / run).max(0.);
    }
    // A tributary runs out into the water it joins.
    if let Some(joined) = r.joins {
        let end = out[out.len() - 1].centre;
        for s in &mut out {
            s.merge *= fade(joined * 0.2, joined * 0.75, s.centre.distance(end));
        }
    }
    out
}

/// The still surface of one pool cut against the ground round it, as
/// `Strip::pond` lays it: for whatever else lies on that water (`ice`).
pub(crate) fn pond_sheet(pool: &Pool, ground: &dyn Fn(f64, f64) -> f64) -> (Vec<[f32; 3]>, Vec<u32>) {
    let mut strip = Strip::default();
    strip.pond(pool, ground);
    (strip.pos, strip.idx)
}

/// Ribbon vertices and triangles being gathered for one mesh.
#[derive(Default)]
struct Strip {
    pos: Vec<[f32; 3]>,
    /// Colour and opacity of each vertex. A ribbon thins to nothing at its
    /// outer edge, so a bank is a soft uneven line, not a painted kerb.
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
    ends: BTreeMap<(i32, i32), Vec<u32>>,
    /// Nodes where a stepped reach or a spillway ends: only there do the
    /// banks arrive at different angles and need closing.
    stepped: BTreeSet<(i32, i32)>,
}

impl Strip {
    /// Join the previous row of `n` vertices starting at `i` to the one at `j`.
    fn bridge(&mut self, i: u32, j: u32, n: u32) {
        for k in 0..n - 1 {
            let (i, j) = (i + k, j + k);
            self.idx.extend([i, j, i + 1, i + 1, j, j + 1]);
        }
    }

    /// Lay an ordinary reach: its shingle into `bed`, its water into `self`
    /// and the stones and rushes of its banks into `dress`.
    fn lay(
        &mut self,
        bed: &mut Strip,
        current: &mut Current,
        dress: &mut Dress,
        ground: &dyn Fn(f64, f64) -> f64,
        drowned: &dyn Fn(f64, f64) -> bool,
        reach: Reach<'_>,
    ) {
        let (mut wet, mut dry) = (None, None);
        let rows = sections(ground, reach);
        // A whole number of pattern tiles, so the current runs on unbroken
        // from one reach into the next.
        let tiles = (rows.len() as f64 * ROW / CURRENT_TILE).round().max(1.);
        current.previous = None;
        for s in rows {
            // Across the strand and out into the first of the tide.
            // Nor does it show through a lake it runs into.
            if s.height < SEAWARD || drowned(s.centre.x, s.centre.y) {
                (wet, dry) = (None, None);
                current.previous = None;
                continue;
            }
            let half = s.width * 0.5;
            let place = |offset: f64, lift: f64| {
                let p = s.centre + s.across * (offset * half);
                let rest = s.level.unwrap_or_else(|| ground(p.x, p.y).max(0.1));
                [p.x as f32, (rest + lift) as f32, p.y as f32]
            };
            // Shingle: a pebbly margin under the thin edge of the water, and
            // bars that stand clear of it, mostly on the inside of a bend.
            let inside = (s.bend * s.width * 9.).clamp(-0.6, 0.6);
            let bar = |salt: f64, lean: f64| {
                // Lens-shaped bars some tens of metres long, never a verge.
                let patch = wobble(s.centre.x * 2.1 + salt, s.centre.y * 2.1 - salt);
                let lens = (patch - 0.25).max(0.);
                0.8 + lens * (0.45 + lean.max(0.)) * fade(3., 6., s.width)
            };
            let (right, left) = (bar(17., -inside), bar(71., inside));
            let tone = mix(
                linear(SHINGLE[0], 1.),
                linear(SHINGLE[1], 1.),
                hash(s.centre, 3),
            );
            let tone = [tone[0], tone[1], tone[2], s.merge as f32];
            let clear = [tone[0], tone[1], tone[2], 0.];
            let index = bed.pos.len() as u32;
            bed.pos.extend([
                place(-right - 0.3, 0.06),
                place(-right, 0.2),
                place(left, 0.2),
                place(left + 0.3, 0.06),
            ]);
            bed.col.extend([clear, tone, tone, clear]);
            if let Some(i) = dry {
                bed.bridge(i, index, 4);
            }
            dry = Some(index);

            // Water: a deep thread that hugs the outside of a bend, brown
            // shallows either side, and a broken pale surface where it falls.
            let f = FEATHER * (1. + 0.45 * wobble(s.centre.x * 9., s.centre.y * 9.));
            let thread = (-s.bend * s.width * 5.).clamp(-0.28, 0.28);
            let broken = fade(0.07, 0.2, s.slope);
            let riffle = 0.18 * broken;
            current.row(
                [-(1. - f), thread - 0.4, thread + 0.4, 1. - f].map(|o| place(o, 0.53)),
                [-(1. - f), thread - 0.4, thread + 0.4, 1. - f].map(|o| o * half),
                s.t * tiles,
                (0.1 + 0.75 * broken) * s.merge,
            );
            let index = self.pos.len() as u32;
            let m = s.merge as f32;
            // Over the strand it spreads thin: the bed shows through and the
            // dark thread goes the colour of the shallows.
            let strand = 1. - fade(SEA + 0.2, SEA + 2.2, s.height);
            let shallow = linear(SHALLOW, (0.72 - 0.2 * strand as f32) * m);
            let deep = mix(linear(DEEP, 0.95 * m), shallow, 0.8 * strand);
            let rows = [
                (-1., 0.12, [shallow[0], shallow[1], shallow[2], 0.]),
                (-(1. - f), 0.42, shallow),
                (thread - 0.4, 0.5, deep),
                (thread + 0.4, 0.5, deep),
                (1. - f, 0.42, shallow),
                (1., 0.12, [shallow[0], shallow[1], shallow[2], 0.]),
            ];
            for (k, (offset, lift, colour)) in rows.into_iter().enumerate() {
                let p = place(offset, lift);
                let broken = if k == 0 || k == 5 {
                    0.
                } else {
                    let at = DVec2::new(f64::from(p[0]), f64::from(p[2]));
                    riffle * (0.3 + 0.7 * hash(at, 5))
                };
                self.pos.push(p);
                self.col.push(mix(colour, linear(FOAM, colour[3]), broken));
            }
            if let Some(i) = wet {
                self.bridge(i, index, 6);
            }
            wet = Some(index);
            if (s.t == 0. || s.t == 1.) && reach.joins.is_none() {
                let (x, z) = if s.t == 0. { reach.a } else { reach.b };
                self.ends
                    .entry((x as i32, z as i32))
                    .or_default()
                    .extend([index + 1, index + 4]);
            }
            if s.merge > 0.9 {
                dress.bank(ground, &s);
            }
        }
    }

    /// Lay a channel that carries falls or cascades: the ribbon runs to each
    /// lip and resumes inside each pool (`falls::Reach::spans`).
    fn lay_reach(
        &mut self,
        ground: &dyn Fn(f64, f64) -> f64,
        reach: &crate::falls::Reach,
        lift: f64,
    ) {
        for span in reach.spans() {
            self.lay_rows(
                reach.a,
                reach.b,
                span.iter().map(|&t| {
                    (
                        t,
                        crate::falls::row(
                            ground,
                            reach.a,
                            reach.b,
                            reach.width,
                            lift,
                            t,
                            reach.shape(t),
                        ),
                    )
                }),
            );
        }
    }

    fn lay_rows(
        &mut self,
        a: (f64, f64),
        b: (f64, f64),
        rows: impl Iterator<Item = (f64, Option<[[f64; 3]; 2]>)>,
    ) {
        let mut previous = None;
        let (deep, shallow) = (linear(DEEP, 0.95), linear(SHALLOW, 0.));
        for (t, row) in rows {
            let Some(row) = row else {
                previous = None;
                continue;
            };
            let index = self.pos.len() as u32;
            let [l, r] = row.map(|edge| Vec3::from(edge.map(|v| v as f32)));
            // The bank wanders in and out along the stream.
            let f = FEATHER * (1. + 0.45 * wobble(f64::from(l.x) * 9., f64::from(l.z) * 9.));
            let f = f as f32;
            self.pos
                .extend([l, l.lerp(r, f), r.lerp(l, f), r].map(|p| p.to_array()));
            self.col.extend([shallow, deep, deep, shallow]);
            if let Some(i) = previous {
                self.bridge(i, index, 4);
            }
            previous = Some(index);
            if t == 0. || t == 1. {
                let (x, z) = if t == 0. { a } else { b };
                // Joins are closed between the solid inner edges.
                self.stepped.insert((x as i32, z as i32));
                self.ends
                    .entry((x as i32, z as i32))
                    .or_default()
                    .extend([index + 1, index + 2]);
            }
        }
    }

    /// Cut the horizontal water surface against the same terrain triangles
    /// that form the visible shoreline. Each wet triangle is emitted once.
    fn pond(&mut self, pool: &Pool, ground: &dyn Fn(f64, f64) -> f64) {
        let step = Pool::STEP;
        let colour = linear(DEEP, 0.93);
        let tiles: BTreeSet<_> = pool
            .wet_vertices()
            .flat_map(|(x, z)| {
                let (x, z) = ((x / step) as i32, (z / step) as i32);
                [(x - 1, z - 1), (x - 1, z), (x, z - 1), (x, z)]
            })
            .collect();
        for (i, j) in tiles {
            let (x, z) = (f64::from(i) * step, f64::from(j) * step);
            let points = [(x, z), (x + step, z), (x, z + step), (x + step, z + step)];
            let depth = points.map(|(x, z)| pool.level - ground(x, z));
            for tri in [[0, 2, 1], [1, 2, 3]] {
                if !tri
                    .iter()
                    .any(|&k| pool.has_vertex(points[k].0, points[k].1))
                {
                    continue;
                }
                let start = self.pos.len() as u32;
                let mut push = |x: f64, z: f64| {
                    self.pos
                        .push([x as f32, (pool.level + 0.06) as f32, z as f32]);
                    self.col.push(colour);
                };
                for k in 0..3 {
                    let (a, b) = (tri[k], tri[(k + 1) % 3]);
                    let ((x, z), (u, v)) = (points[a], points[b]);
                    if depth[a] > 0. {
                        push(x, z);
                    }
                    if (depth[a] > 0.) != (depth[b] > 0.) {
                        let t = depth[a] / (depth[a] - depth[b]);
                        push(x + (u - x) * t, z + (v - z) * t);
                    }
                }
                for k in 2..self.pos.len() as u32 - start {
                    self.idx.extend([start, start + k - 1, start + k]);
                }
            }
        }
    }

    /// Everything in `over` is drawn after, and so on top of, this strip.
    fn under(mut self, over: Strip) -> Strip {
        let base = self.pos.len() as u32;
        self.pos.extend(over.pos);
        self.col.extend(over.col);
        self.idx.extend(over.idx.into_iter().map(|i| i + base));
        self.stepped.extend(over.stepped);
        for (at, edges) in over.ends {
            self.ends
                .entry(at)
                .or_default()
                .extend(edges.into_iter().map(|i| i + base));
        }
        self
    }

    fn mesh(mut self, current: Current) -> Option<Mesh> {
        // Reaches can share a centreline point while their banks end at
        // different angles. Close the join with their actual edges.
        for ((x, z), mut edges) in self.ends {
            if edges.len() < 4 || !self.stepped.contains(&(x, z)) {
                continue;
            }
            let (x, z) = (x as f32, z as f32);
            let angle = |i: u32| {
                let [a, _, b] = self.pos[i as usize];
                (b - z).atan2(a - x)
            };
            edges.sort_by(|&a, &b| angle(b).total_cmp(&angle(a)));
            for k in 2..edges.len() {
                self.idx.extend([edges[0], edges[k - 1], edges[k]]);
            }
        }
        if self.pos.is_empty() {
            return None;
        }
        let mut uv = vec![PLAIN_UV; self.pos.len()];
        let base = self.pos.len() as u32;
        self.pos.extend(current.pos);
        self.col.extend(current.col);
        uv.extend(current.uv);
        self.idx.extend(current.idx.into_iter().map(|i| i + base));
        let normals = vec![[0., 1., 0.]; self.pos.len()];
        Some(
            Mesh::new(
                PrimitiveTopology::TriangleList,
                RenderAssetUsages::default(),
            )
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
            .with_inserted_indices(Indices::U32(self.idx)),
        )
    }
}

/// Metres of stream one tile of the current's pattern covers along the flow.
const CURRENT_TILE: f64 = 9.;
/// Metres across the flow that the pattern's lanes span, and the share of
/// the texture's width they take. The rest of the texture is plain, for the
/// body of the water and the shingle, which share its material.
const CURRENT_SPAN: f64 = 20.;
const CURRENT_SHARE: f64 = 0.75;
const PLAIN_UV: [f32; 2] = [1., 0.];

/// The moving surface of the water: faint threads of current on a quiet
/// reach, broken white water where it falls. It is drawn in the water's own
/// mesh, after the body, so it always lies on top of it.
#[derive(Default)]
struct Current {
    pos: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
    previous: Option<u32>,
}

impl Current {
    /// One row of four points across the water, `offsets` metres from the
    /// centreline, `along` pattern tiles down the reach.
    fn row(&mut self, points: [[f32; 3]; 4], offsets: [f64; 4], along: f64, strength: f64) {
        let index = self.pos.len() as u32;
        for (k, (p, offset)) in points.into_iter().zip(offsets).enumerate() {
            let u = (0.5 + offset / CURRENT_SPAN) * CURRENT_SHARE;
            self.pos.push(p);
            self.uv
                .push([u.clamp(0.01, CURRENT_SHARE - 0.02) as f32, along as f32]);
            let edge = if k == 0 || k == 3 { 0.25 } else { 1. };
            self.col.push(linear(FOAM, (strength * edge) as f32));
        }
        if let Some(i) = self.previous {
            for k in 0..3 {
                let (i, j) = (i + k, index + k);
                self.idx.extend([i, j, i + 1, i + 1, j, j + 1]);
            }
        }
        self.previous = Some(index);
    }
}

/// White everywhere; its opacity carries pale threads drawn out along the
/// flow in wandering lanes, beside a plain opaque margin (`PLAIN_UV`).
fn current_texture() -> Image {
    use bevy::image::{ImageAddressMode, ImageSampler};
    use std::f64::consts::TAU;
    let mut image = crate::falls::texture(256, |u, v| {
        if u >= 0.8 {
            return [1.; 4];
        }
        let across = u / CURRENT_SHARE * 4.;
        let wander = 0.045 * (TAU * v).sin() + 0.02 * (TAU * 3. * v).sin();
        let lane = fade(0.6, 0.9, crate::falls::wave(across + wander, 2.1));
        // Long threads, each lane out of step with its neighbours.
        let step = 3.7 * crate::falls::wave(across * 0.5, 4.4) + 1.9 * crate::falls::wave(across, 7.);
        let dash = fade(0.35, 0.95, 0.5 + 0.5 * (TAU * (v + step)).sin());
        [1., 1., 1., lane * dash * (1. - fade(0.7, 0.75, u))]
    });
    // Keep the plain margin plain: no wrap across the flow, and no mip so
    // small that the lanes bleed into it.
    const MIPS: u32 = 6;
    let bytes: usize = (0..MIPS).map(|m| (256usize >> m).pow(2) * 4).sum();
    if let Some(data) = image.data.as_mut() {
        data.truncate(bytes);
    }
    image.texture_descriptor.mip_level_count = MIPS;
    if let ImageSampler::Descriptor(sampler) = &mut image.sampler {
        sampler.address_mode_u = ImageAddressMode::ClampToEdge;
    }
    image
}

/// The material of the current, moved by `flow`.
#[derive(Resource)]
pub struct Flowing(Handle<StandardMaterial>);

/// Run the current downstream on the preview's visual clock, so the water
/// holds still while the island is paused.
pub fn flow(
    time: Res<Time>,
    feed: Res<Feed>,
    flowing: Option<Res<Flowing>>,
    mut clock: Local<crate::scene::SwayClock>,
    mut drawn: Local<Option<f32>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(flowing) = flowing else {
        return;
    };
    let now = clock.tick(feed.view.visual_time(), feed.view.speed, time.delta_secs());
    if *drawn == Some(now) {
        return;
    }
    *drawn = Some(now);
    if let Some(m) = materials.get_mut(&flowing.0) {
        let along = (f64::from(now) * 1.3 / CURRENT_TILE).fract() as f32;
        m.uv_transform = Affine2::from_translation(Vec2::new(0., -along));
    }
}

/// The solid things along a watercourse: bank stones, boulders standing in
/// a steep reach and clumps of rushes beside a slow one.
#[derive(Default)]
struct Dress {
    pos: Vec<[f32; 3]>,
    normal: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
}

impl Dress {
    fn bank(&mut self, ground: &dyn Fn(f64, f64) -> f64, s: &Section) {
        if s.t == 0. {
            // The next reach up dresses this section.
            return;
        }
        let half = s.width * 0.5;
        let steep = fade(0.06, 0.18, s.slope);
        for (k, side) in [-1., 1.].into_iter().enumerate() {
            let salt = 20 + 10 * k as u32;
            let roll = |n: u32| hash(s.centre, salt + n);
            let along = DVec2::new(s.across.y, -s.across.x) * ((roll(0) - 0.5) * ROW);
            if roll(1) < 0.1 + 0.5 * steep {
                let p = s.centre + along + s.across * (side * half * (0.82 + 0.45 * roll(2)));
                let size = (0.22 + 0.75 * roll(3) * roll(3)) * (1. + 0.6 * steep);
                self.stone(ground, p, size.min(0.3 + half * 0.5), roll(4));
            }
            if s.slope < 0.07 && roll(5) < 0.3 {
                let p = s.centre - along + s.across * (side * half * (0.92 + 0.3 * roll(6)));
                self.rushes(ground, p, roll(7));
            }
        }
        if roll_mid(s) < 0.35 * steep {
            let p = s.centre + s.across * (half * (hash(s.centre, 61) - 0.5));
            let size = 0.3 + 0.5 * hash(s.centre, 62);
            self.stone(ground, p, size.min(half * 0.45), hash(s.centre, 63));
        }
    }

    /// A weathered boulder: a low lopsided dome sunk into the ground.
    fn stone(&mut self, ground: &dyn Fn(f64, f64) -> f64, p: DVec2, size: f64, roll: f64) {
        let y = ground(p.x, p.y);
        if y < 0.3 {
            return;
        }
        const SIDES: usize = 6;
        let jig = |n: u32| 0.75 + 0.45 * hash(p, 80 + n);
        let ring = |radius: f64, h: f64, salt: u32| -> [Vec3; SIDES] {
            std::array::from_fn(|k| {
                let turn = (k as f64 + roll) / SIDES as f64 * std::f64::consts::TAU;
                let r = size * radius * jig(salt + k as u32);
                Vec3::new(
                    (p.x + turn.cos() * r) as f32,
                    (y + size * h * jig(salt + 7 + k as u32)) as f32,
                    (p.y + turn.sin() * r * 0.8) as f32,
                )
            })
        };
        let (foot, girth, crown) = (
            ring(0.95, -0.3, 0),
            ring(1., 0.22, 20),
            ring(0.5, 0.5, 40),
        );
        let top = crown.iter().sum::<Vec3>() / SIDES as f32 + Vec3::Y * (0.06 * size) as f32;
        let tone = mix(linear(STONE[0], 1.), linear(STONE[1], 1.), roll);
        let mut face = |tri: [Vec3; 3]| {
            let n = (tri[1] - tri[0]).cross(tri[2] - tri[0]).normalize_or_zero();
            for v in tri {
                self.pos.push(v.to_array());
                self.normal.push(n.to_array());
                self.col.push(tone);
            }
        };
        for k in 0..SIDES {
            let j = (k + 1) % SIDES;
            for (lo, hi) in [(&foot, &girth), (&girth, &crown)] {
                face([lo[k], hi[k], lo[j]]);
                face([lo[j], hi[k], hi[j]]);
            }
            face([crown[k], top, crown[j]]);
        }
    }

    /// A clump of rushes: stiff blades leaning out from one root.
    fn rushes(&mut self, ground: &dyn Fn(f64, f64) -> f64, p: DVec2, roll: f64) {
        let y = ground(p.x, p.y);
        if y < 0.5 {
            return;
        }
        let blades = 10 + (roll * 7.) as u32;
        for k in 0..blades {
            let r = |n: u32| hash(p, 100 + k * 7 + n);
            let turn = r(0) * std::f64::consts::TAU;
            let out = DVec2::new(turn.cos(), turn.sin());
            let root = p + out * (0.05 + 0.3 * r(1));
            let side = DVec2::new(-out.y, out.x) * 0.08;
            let tall = 0.7 + 0.7 * r(2);
            let tip = root + out * (0.12 + 0.3 * r(3));
            let tone = mix(linear(RUSH[0], 1.), linear(RUSH[1], 1.), r(4) * 0.8 + roll * 0.2);
            let dark = [tone[0] * 0.7, tone[1] * 0.7, tone[2] * 0.7, 1.];
            for (q, h, c) in [
                (root - side, 0., dark),
                (root + side, 0., dark),
                (tip, tall, tone),
            ] {
                self.pos.push([q.x as f32, (y + h) as f32, q.y as f32]);
                self.normal.push([0., 1., 0.]);
                self.col.push(c);
            }
        }
    }

    fn mesh(self) -> Option<Mesh> {
        (!self.pos.is_empty()).then(|| {
            Mesh::new(
                PrimitiveTopology::TriangleList,
                RenderAssetUsages::default(),
            )
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normal)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
        })
    }
}

fn roll_mid(s: &Section) -> f64 {
    hash(s.centre, 60)
}

/// Water width of a stream, shared with the sim so a built crossing's
/// abutments stand on the banks Preview draws.
pub fn width(cells: u32) -> f64 {
    sim_core::crossings::stream_width(cells)
}

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    feed: Res<Feed>,
    drawn: Res<crate::terrain::HillsideGround>,
) {
    let g = &feed.ground;
    let surface = |x: f64, z: f64| crate::terrain::surface(g, x, z);
    // Streams rest on whichever is higher: the true surface or the drawn mesh,
    // so a ribbon never sinks under a terrain triangle and every channel, plain
    // or falling, meets its neighbours at the same height.
    let resting = |x: f64, z: f64| surface(x, z).max(drawn.height(x, z));
    let burn = &g.reach_burn;
    let (mut water, mut bed, mut dress) = (Strip::default(), Strip::default(), Dress::default());
    let mut current = Current::default();
    // Falls and cascades: found on the drawn ground along each channel that
    // is not the broad burn, kept off roads and away from buildings.
    let pools: Vec<_> = feed.view.drainage.pools().collect();
    let flooded = |x, z| {
        pools
            .iter()
            .any(|p| p.has_vertex(x, z) && resting(x, z) < p.level)
    };
    let segments: Vec<crate::falls::Segment> = feed
        .view
        .drainage
        .channels()
        .filter(|&((x, y), (u, w), cells)| {
            cells >= MIN_CELLS
                && feed.view.drainage.spillway((x, y)).is_none()
                && !burn.carries(x, y)
                && !flooded(x, y)
                && !flooded(u, w)
                && !(surface(x, y) < 1. && surface(u, w) < 1.)
        })
        .map(|(a, b, cells)| crate::falls::Segment {
            a,
            b,
            cells,
            width: width(cells),
        })
        .collect();
    let roads: Vec<(DVec2, DVec2)> = feed
        .network
        .routes
        .iter()
        .flat_map(|r| {
            r.points
                .windows(2)
                .map(|w| (DVec2::new(w[0][0], w[0][1]), DVec2::new(w[1][0], w[1][1])))
        })
        .collect();
    let rooms: Vec<DVec2> = feed
        .data
        .rooms
        .iter()
        .map(|r| DVec2::new(r.x, r.y))
        .collect();
    let clear = |p: DVec2, r: f64| {
        rooms.iter().all(|q| q.distance(p) > r + 60.)
            && roads.iter().all(|&(a, b)| {
                let ab = b - a;
                let t = ((p - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0., 1.);
                (a + ab * t).distance(p) > r + 12.
            })
    };
    let plan = crate::falls::plan(&segments, &resting, &clear);
    let low = |x: f64, z: f64| surface(x, z).min(drawn.height(x, z));
    let starts: BTreeSet<(i64, i64)> = feed
        .view
        .drainage
        .channels()
        .map(|((x, y), _, _)| (x as i64, y as i64))
        .collect();
    for ((x, y), (u, w), cells) in feed.view.drainage.channels() {
        if cells < MIN_CELLS {
            continue;
        }
        let cut = feed.view.drainage.spillway((x, y));
        // Only the land part: skip channels that start and end in the sea.
        // Each row thins out by itself as it comes down to the tide line.
        if cut.is_none() && surface(x, y) < SEAWARD && surface(u, w) < SEAWARD {
            continue;
        }
        if let Some(reach) = plan.iter().find(|r| r.a == (x, y)) {
            water.lay_reach(&resting, reach, crate::falls::LIFT);
            continue;
        }
        let reach = Reach {
            a: (x, y),
            b: (u, w),
            cells,
            bed: cut,
            extra: if burn.carries(x, y) { BROAD_WATER } else { 0. },
            outlet: !starts.contains(&(u as i64, w as i64)),
            joins: feed.view.drainage.joins((x, y), (u, w)),
        };
        water.lay(&mut bed, &mut current, &mut dress, &resting, &flooded, reach);
    }
    crate::falls::spawn(
        &mut commands,
        &mut meshes,
        &mut materials,
        &mut images,
        &plan,
        &resting,
        &low,
    );
    let sites = crate::falls::sites(&plan);
    if std::env::args().any(|a| a == "--print-falls") {
        for (i, s) in sites.iter().enumerate() {
            println!(
                "falls {i}: {:?}, {:.1} m drop, pool at x {:.0} z {:.0} (height {:.0} m)",
                s.kind, s.drop, s.pool.x, s.pool.z, s.pool.y
            );
        }
    }
    commands.insert_resource(crate::falls::Sites(sites));
    for pool in feed.view.drainage.pools() {
        water.pond(pool, &|x, z| {
            // Built ground and maintained crossings keep their surfaces.
            if g.kernel.gap(x, z) < 45. {
                return pool.level;
            }
            drawn
                .height(x, z)
                .max(sim_core::geography::relief(feed.seed, x, z))
        });
    }
    if let Some(mesh) = dress.mesh() {
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(materials.add(StandardMaterial {
                perceptual_roughness: 0.95,
                reflectance: 0.2,
                cull_mode: None,
                double_sided: true,
                ..default()
            })),
            Transform::default(),
        ));
    }
    let Some(mesh) = bed.under(water).mesh(current) else {
        return;
    };
    let material = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(current_texture())),
        perceptual_roughness: 0.22,
        reflectance: 0.45,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        ..default()
    });
    commands.insert_resource(Flowing(material.clone()));
    commands.spawn((
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(material),
        Transform::default(),
        NotShadowCaster,
        NotShadowReceiver,
    ));
}
