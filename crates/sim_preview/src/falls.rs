//! Waterfalls and stepped cascades on the island's mountain streams.
//! Presentation only: the kernel's drainage and travel are untouched.
//!
//! Each drawn channel is sampled along its winding course (`streams::course`)
//! on the drawn ground. Where the profile drops sharply and the ground below
//! eases off, the stream gets a step: the water runs out flat over a rock
//! shelf to a lip, falls clear of the rock face into a plunge pool held by a
//! rock rim, and spills over the rim's outlet back into its channel. The
//! strongest big drops become waterfalls; smaller drops on other streams
//! become stepped cascades of up to three short falls.
//!
//! `streams::build` lays the ribbon around each step from the same `row`
//! function, so the ribbon ends exactly at the lip and resumes inside the
//! pool. The falling sheet, its pale streaks, the foam in the pool and the
//! spray at the foot move with the preview's visual clock and hold still
//! while the island is paused (`flow`).
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::math::{Affine2, DVec2};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f64::consts::TAU;

/// Metres between profile samples along a channel.
pub const DS: f64 = 4.;
/// Height of the water ribbon above the ground (as `streams` lays it).
pub const LIFT: f64 = 0.55;
/// The stream ribbon under the edge of a pool sits this far below the pool's
/// surface, so the pool covers it.
const SINK: f64 = 0.08;
/// Fall of the water spilling over a pool's rim, metres per metre.
const CHUTE: f64 = 0.65;
/// Ground may rise this much inside a shelf or pool before the step is refused.
const HUMP: f64 = 0.3;
/// Most waterfalls and most cascade sites drawn on one island.
const MAX_FALLS: usize = 6;
const MAX_CASCADES: usize = 14;
/// Least distance between two waterfalls, and between any two sites.
const FALLS_APART: f64 = 700.;
const SITES_APART: f64 = 320.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A tall free fall off a rock shelf.
    Falls,
    /// One step of a stepped cascade: a short drop hugging the rock.
    Cascade,
}

/// What a step needs from the profile, in metres.
#[derive(Clone, Copy, Debug)]
pub struct Spec {
    pub kind: Kind,
    pub min_drop: f64,
    pub ledge_min: f64,
    pub ledge_max: f64,
    /// Plunge pool radius along the stream.
    pub radius: f64,
    /// Ground needed beyond the pool for the outlet to rejoin the channel.
    pub tail: f64,
    /// Highest the pool's rim may stand over the ground below it.
    pub max_sill: f64,
    pub max_steps: usize,
    /// Least ground between two steps on one channel.
    pub gap: f64,
}

impl Spec {
    /// The search for a channel whose water is `width` metres wide.
    pub fn new(kind: Kind, width: f64) -> Self {
        match kind {
            Kind::Falls => Spec {
                kind,
                min_drop: 8.,
                ledge_min: 10.,
                ledge_max: 32.,
                radius: (0.65 * width + 3.5).clamp(5., 8.5),
                tail: 12.,
                max_sill: 3.,
                max_steps: 1,
                gap: 0.,
            },
            Kind::Cascade => Spec {
                kind,
                min_drop: 2.4,
                ledge_min: 4.,
                ledge_max: 12.,
                radius: (0.45 * width + 2.3).clamp(3., 5.),
                tail: 6.,
                max_sill: 1.6,
                max_steps: 3,
                gap: 4.,
            },
        }
    }

    /// Profile samples from the face to the pool's outlet.
    fn pool_samples(&self) -> usize {
        ((1.8 * self.radius) / DS).ceil().max(1.) as usize
    }
}

/// One step found on a profile: sample indices of the lip (where the water
/// leaves the ground for the shelf), the face (where it falls) and the
/// pool's outlet, and the height the shelf stands over the ground at the face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut {
    pub lip: usize,
    pub face: usize,
    pub exit: usize,
    pub drop: f64,
}

/// Steps along a channel profile `h` (ground height every `DS` metres,
/// upstream first), best first, then sorted upstream to downstream. A step
/// needs the ground to fall by `min_drop` under a shelf that nothing pokes
/// through, then to stay below the face's foot for the pool and keep falling
/// past the outlet. The first and last samples (the lattice points other
/// channels join at) are never moved. Pure and deterministic.
pub fn find_steps(h: &[f64], spec: &Spec) -> Vec<Cut> {
    let n = h.len();
    let need = |m: f64| (m / DS).ceil() as usize;
    let (lmin, lmax) = (need(spec.ledge_min).max(1), need(spec.ledge_max).max(1));
    let (pool, tail, gap) = (spec.pool_samples(), need(spec.tail), need(spec.gap));
    let mut found = vec![];
    for lip in 1..n {
        let top = h[lip];
        for face in lip + lmin..=lip + lmax {
            let exit = face + pool;
            if exit + tail + 1 >= n {
                break;
            }
            // A hump under the shelf would bury it; a longer shelf keeps it.
            if h[lip..=face].iter().any(|&y| y > top + HUMP) {
                break;
            }
            let drop = top - h[face];
            if drop < spec.min_drop {
                continue;
            }
            let base = h[face];
            if h[face..=exit].iter().any(|&y| y > base + HUMP) {
                continue;
            }
            let sill = base - h[exit];
            if !(0.2..=spec.max_sill).contains(&sill) {
                continue;
            }
            if h[exit..=exit + tail].iter().any(|&y| y > base) {
                continue;
            }
            let score = drop - 0.08 * (face - lip) as f64 * DS;
            found.push((
                score,
                Cut {
                    lip,
                    face,
                    exit,
                    drop,
                },
            ));
        }
    }
    found.sort_by(|a, b| {
        b.0.total_cmp(&a.0)
            .then(a.1.lip.cmp(&b.1.lip))
            .then(a.1.face.cmp(&b.1.face))
    });
    let mut chosen: Vec<Cut> = vec![];
    for (_, c) in found {
        if chosen.len() >= spec.max_steps {
            break;
        }
        let end = |c: &Cut| c.exit + tail;
        if chosen
            .iter()
            .all(|o| c.lip > end(o) + gap || end(&c) + gap < o.lip)
        {
            chosen.push(c);
        }
    }
    chosen.sort_by_key(|c| c.lip);
    chosen
}

/// How the water surface departs from the ground at one point of a reach.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// Height of the water surface.
    pub y: f64,
    /// Rise with the ground where it is higher (outlets), or stay flat (shelves).
    pub follow: bool,
    /// Width of the water as a multiple of the channel's.
    pub widen: f64,
}

/// One fall or cascade step on a channel, in world metres.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub kind: Kind,
    /// Course parameters (0..1 along the channel) of the lip, the face, the
    /// ribbon's restart inside the pool, the pool's outlet and the chute's end.
    pub lip_t: f64,
    pub face_t: f64,
    pub open_t: f64,
    pub exit_t: f64,
    pub chute_t: f64,
    /// Water surface on the shelf, and of the pool.
    pub lip_y: f64,
    pub pool_y: f64,
    /// The lip's centre and the downstream direction there.
    pub face: DVec2,
    pub dir: DVec2,
    /// Pool centre and radii along and across the stream.
    pub centre: DVec2,
    pub radii: (f64, f64),
    /// How far the falling water lands out from the face.
    pub throw: f64,
    /// The water's width at the lip.
    pub width: f64,
    /// How much wider the water spreads at the lip than in the channel.
    pub spread: f64,
}

impl Step {
    pub fn drop(&self) -> f64 {
        self.lip_y - self.pool_y
    }

    /// Where the falling water meets the pool.
    pub fn foot(&self) -> DVec2 {
        self.face + self.dir * self.throw
    }

    /// True when `p` lies inside the pool's outline scaled by `k`.
    pub fn in_pool(&self, p: DVec2, k: f64) -> bool {
        let d = p - self.centre;
        let across = DVec2::new(-self.dir.y, self.dir.x);
        let (u, v) = (d.dot(self.dir) / self.radii.0, d.dot(across) / self.radii.1);
        u * u + v * v <= k * k
    }
}

/// One channel segment with its steps, upstream to downstream.
#[derive(Clone, Debug, PartialEq)]
pub struct Reach {
    pub a: (f64, f64),
    pub b: (f64, f64),
    pub width: f64,
    pub steps: Vec<Step>,
}

impl Reach {
    pub fn length(&self) -> f64 {
        (self.b.0 - self.a.0).hypot(self.b.1 - self.a.1).max(1.)
    }

    /// The segment's normal, along which the ribbon's two edges lie.
    pub fn across(&self) -> DVec2 {
        across(self.a, self.b)
    }

    /// The water surface at `t`, or `None` where it simply follows the ground.
    pub fn shape(&self, t: f64) -> Option<Shape> {
        const E: f64 = 1e-9;
        let len = self.length();
        for s in &self.steps {
            if t >= s.lip_t - E && t <= s.face_t + E {
                let f = ((t - s.lip_t) / (s.face_t - s.lip_t)).clamp(0., 1.);
                return Some(Shape {
                    y: s.lip_y,
                    follow: false,
                    widen: 1. + (s.spread - 1.) * f * f,
                });
            }
            if t >= s.open_t - E && t <= s.chute_t + E {
                let over = (t - s.exit_t).max(0.) * len;
                return Some(Shape {
                    y: s.pool_y - SINK - over * CHUTE,
                    follow: true,
                    widen: 1.,
                });
            }
        }
        None
    }

    /// The ribbon runs as lists of course parameters: from the segment's
    /// start to the first lip's face, from inside each pool to the next face,
    /// and from inside the last pool to the segment's end. Nothing is laid
    /// between a face and its pool, where the falling sheet is.
    pub fn spans(&self) -> Vec<Vec<f64>> {
        let len = self.length();
        let fine: Vec<(f64, f64)> = self
            .steps
            .iter()
            .flat_map(|s| [(s.lip_t, s.face_t), (s.open_t, s.chute_t)])
            .collect();
        let marks: Vec<f64> = self
            .steps
            .iter()
            .flat_map(|s| [s.lip_t, s.exit_t])
            .collect();
        let rows = |t0: f64, t1: f64| {
            let steps = ((t1 - t0) * len / 8.).ceil().max(1.) as usize;
            let mut ts: Vec<f64> = (0..=steps)
                .map(|k| t0 + (t1 - t0) * k as f64 / steps as f64)
                .collect();
            for &(f0, f1) in &fine {
                let (f0, f1) = (f0.max(t0), f1.min(t1));
                let n = ((f1 - f0) * len / 2.).ceil() as usize;
                for k in 1..n {
                    ts.push(f0 + (f1 - f0) * k as f64 / n as f64);
                }
            }
            ts.extend(marks.iter().copied().filter(|&m| m > t0 && m < t1));
            ts.sort_by(f64::total_cmp);
            ts.dedup_by(|x, y| (*x - *y).abs() < 1e-7);
            ts
        };
        let mut out = vec![];
        let mut start = 0.;
        for s in &self.steps {
            out.push(rows(start, s.face_t));
            start = s.open_t;
        }
        out.push(rows(start, 1.));
        out
    }
}

fn across(a: (f64, f64), b: (f64, f64)) -> DVec2 {
    let (dx, dz) = (b.0 - a.0, b.1 - a.1);
    let len = dx.hypot(dz).max(1.);
    DVec2::new(-dz / len, dx / len)
}

/// The two edge points of the ribbon at `t` on the channel `a` to `b`
/// (`width` wide, `lift` above `ground`), or `None` where a ground-following
/// row is under the sea. Every ribbon row and every lip comes from here.
pub fn row(
    ground: &dyn Fn(f64, f64) -> f64,
    a: (f64, f64),
    b: (f64, f64),
    width: f64,
    lift: f64,
    t: f64,
    shape: Option<Shape>,
) -> Option<[[f64; 3]; 2]> {
    let n = across(a, b);
    let (cx, cz) = crate::streams::course(a, b, t);
    if shape.is_none() && ground(cx, cz) < 0.2 {
        return None;
    }
    let w = width * shape.map_or(1., |s| s.widen);
    Some([-1., 1.].map(|s| {
        let (px, pz) = (cx + n.x * w * 0.5 * s, cz + n.y * w * 0.5 * s);
        let g = ground(px, pz).max(0.1) + lift;
        let y = match shape {
            None => g,
            Some(sh) if sh.follow => sh.y.max(g),
            Some(sh) => sh.y,
        };
        [px, y, pz]
    }))
}

/// Ground heights every `DS` metres along the channel's drawn course.
pub fn profile(ground: &dyn Fn(f64, f64) -> f64, a: (f64, f64), b: (f64, f64)) -> Vec<f64> {
    let len = (b.0 - a.0).hypot(b.1 - a.1).max(1.);
    let n = (len / DS).ceil().max(1.) as usize;
    (0..=n)
        .map(|k| {
            let (x, z) = crate::streams::course(a, b, k as f64 / n as f64);
            ground(x, z)
        })
        .collect()
}

/// Turn a profile step into world geometry, checking the pool on the real
/// ground around it. `None` when the pool would not hold water or the outlet
/// would not land back in the channel.
pub fn place(
    ground: &dyn Fn(f64, f64) -> f64,
    a: (f64, f64),
    b: (f64, f64),
    width: f64,
    spec: &Spec,
    cut: &Cut,
    samples: usize,
) -> Option<Step> {
    let len = (b.0 - a.0).hypot(b.1 - a.1).max(1.);
    let t = |k: usize| k as f64 / samples as f64;
    let at = |t: f64| {
        let (x, z) = crate::streams::course(a, b, t);
        DVec2::new(x, z)
    };
    let (lip_t, face_t) = (t(cut.lip), t(cut.face));
    let lip = at(lip_t);
    let lip_y = ground(lip.x, lip.y) + LIFT;
    let face = at(face_t);
    let dir = (at(face_t + 0.5 / len) - at(face_t - 0.5 / len)).try_normalize()?;
    let side = DVec2::new(-dir.y, dir.x);
    let falls = spec.kind == Kind::Falls;
    let r = spec.radius;
    let spread = if falls {
        1. + 0.25 * (cut.drop / 10.).min(1.6)
    } else {
        1.1
    };
    let radii = (r, 0.85 * r + 0.75 * width * spread);
    let centre = face + dir * (0.8 * r);
    // The pool's surface clears every bit of ground in front of the face.
    let mut floor = f64::MIN;
    for ring in 0..=3 {
        for k in 0..12 {
            let ang = k as f64 / 12. * TAU;
            let f = ring as f64 / 3.;
            let p = centre + dir * (ang.cos() * radii.0 * f) + side * (ang.sin() * radii.1 * f);
            if (p - face).dot(dir) < 0.5 {
                continue;
            }
            floor = floor.max(ground(p.x, p.y));
        }
    }
    let pool_y = floor + if falls { 0.35 } else { 0.22 };
    if lip_y - pool_y < spec.min_drop * 0.75 {
        return None;
    }
    let exit_t = face_t + 1.8 * r / len;
    let open_t = exit_t - 0.35 * r / len;
    let exit = at(exit_t);
    let sill = pool_y - ground(exit.x, exit.y);
    if sill > spec.max_sill + LIFT {
        return None;
    }
    let tail_end = t(cut.exit) + spec.tail / len;
    let chute_t = (exit_t + ((sill.max(0.) + 0.6) / CHUTE + 2.) / len).min(tail_end);
    if chute_t + 1. / len >= 1. {
        return None;
    }
    let throw = if falls {
        (0.16 * cut.drop).clamp(1.2, 4.)
    } else {
        0.5
    };
    let step = Step {
        kind: spec.kind,
        lip_t,
        face_t,
        open_t,
        exit_t,
        chute_t,
        lip_y,
        pool_y,
        face,
        dir,
        centre,
        radii,
        throw,
        width: width * spread,
        spread,
    };
    // The ribbon must restart inside the pool, past the face.
    let open = at(open_t);
    if !step.in_pool(open, 0.95) || (open - face).dot(dir) < 0.5 {
        return None;
    }
    Some(step)
}

/// A channel segment that may carry a step: `a` to `b`, gathering `cells`
/// drainage cells, with water `width` wide.
#[derive(Clone, Copy, Debug)]
pub struct Segment {
    pub a: (f64, f64),
    pub b: (f64, f64),
    pub cells: u32,
    pub width: f64,
}

/// Choose the island's falls and cascades. The strongest drops on the
/// strongest streams become waterfalls, spaced apart; smaller drops on other
/// streams become cascades. `clear(p, r)` says whether a site of radius `r`
/// at `p` keeps off roads and buildings. Deterministic for the same input.
pub fn plan(
    segments: &[Segment],
    ground: &dyn Fn(f64, f64) -> f64,
    clear: &dyn Fn(DVec2, f64) -> bool,
) -> Vec<Reach> {
    let strength = |cells: u32| {
        (cells as f64 / crate::streams::MIN_CELLS as f64)
            .sqrt()
            .min(4.)
    };
    let mut falls = vec![];
    let mut cascades = vec![];
    for (i, s) in segments.iter().enumerate() {
        if ground(s.a.0, s.a.1) < 4. || ground(s.b.0, s.b.1) < 4. {
            continue;
        }
        let h = profile(ground, s.a, s.b);
        let samples = h.len() - 1;
        let steps = |kind| {
            let spec = Spec::new(kind, s.width);
            find_steps(&h, &spec)
                .iter()
                .filter_map(|c| place(ground, s.a, s.b, s.width, &spec, c, samples))
                .collect::<Vec<_>>()
        };
        let big = steps(Kind::Falls);
        if let Some(f) = big.first() {
            falls.push((f.drop() * strength(s.cells), i, big));
        }
        let small = steps(Kind::Cascade);
        if !small.is_empty() {
            let drop: f64 = small.iter().map(Step::drop).sum();
            cascades.push((drop * strength(s.cells), i, small));
        }
    }
    let order = |a: &(f64, usize, Vec<Step>), b: &(f64, usize, Vec<Step>)| {
        b.0.total_cmp(&a.0).then(a.1.cmp(&b.1))
    };
    falls.sort_by(order);
    cascades.sort_by(order);
    let mut out: Vec<Reach> = vec![];
    let mut sites: Vec<(DVec2, Kind)> = vec![];
    let mut take = |list: Vec<(f64, usize, Vec<Step>)>, kind: Kind, most: usize| {
        let mut taken = 0;
        for (_, i, steps) in list {
            if taken >= most {
                break;
            }
            let s = &segments[i];
            if out.iter().any(|r| r.a == s.a) {
                continue;
            }
            let at = steps[0].centre;
            let apart = |&(p, k): &(DVec2, Kind)| {
                let need = if k == Kind::Falls && kind == Kind::Falls {
                    FALLS_APART
                } else {
                    SITES_APART
                };
                p.distance(at) >= need
            };
            if !sites.iter().all(apart)
                || !steps.iter().all(|st| {
                    clear(st.face, st.radii.1 + 25.) && clear(st.centre, st.radii.1 + 25.)
                })
            {
                continue;
            }
            sites.push((at, kind));
            out.push(Reach {
                a: s.a,
                b: s.b,
                width: s.width,
                steps,
            });
            taken += 1;
        }
    };
    take(falls, Kind::Falls, MAX_FALLS);
    take(cascades, Kind::Cascade, MAX_CASCADES);
    out
}

/// Gathered triangles for one mesh, in world metres.
#[derive(Default)]
pub struct Geo {
    pub pos: Vec<[f32; 3]>,
    pub uv: Vec<[f32; 2]>,
    pub col: Vec<[f32; 4]>,
    pub idx: Vec<u32>,
}

impl Geo {
    fn vert(&mut self, p: [f64; 3], uv: [f64; 2], col: [f32; 4]) -> u32 {
        self.pos.push([p[0] as f32, p[1] as f32, p[2] as f32]);
        self.uv.push([uv[0] as f32, uv[1] as f32]);
        self.col.push(col);
        self.pos.len() as u32 - 1
    }

    fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.idx.extend([a, b, c, b, d, c]);
    }

    /// The mesh with positions relative to `anchor`; `flat` gives faceted rock.
    fn mesh(self, anchor: Vec3, flat: bool) -> Option<Mesh> {
        if self.idx.is_empty() {
            return None;
        }
        let pos: Vec<[f32; 3]> = self
            .pos
            .iter()
            .map(|p| (Vec3::from_array(*p) - anchor).to_array())
            .collect();
        let mut m = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
        .with_inserted_indices(Indices::U32(self.idx));
        if flat {
            m.duplicate_vertices();
            m.compute_flat_normals();
        } else {
            m.compute_smooth_normals();
        }
        Some(m)
    }
}

fn hash(a: i64, b: i64) -> f64 {
    let mut v =
        (a as u64).wrapping_mul(0x9e3779b97f4a7c15) ^ (b as u64).wrapping_mul(0xd1b54a32d192ed03);
    v = (v ^ (v >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    v = (v ^ (v >> 27)).wrapping_mul(0x94d049bb133111eb);
    ((v ^ (v >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

/// Deterministic jitter in -1..1 for a point of rock.
fn jag(p: DVec2, salt: i64) -> f64 {
    hash(
        (p.x * 4.).round() as i64 + salt * 7919,
        (p.y * 4.).round() as i64,
    ) * 2.
        - 1.
}

fn linear(c: u32, shade: f64) -> [f32; 4] {
    let l = crate::style::color(c).to_linear();
    let k = shade as f32;
    [l.red * k, l.green * k, l.blue * k, 1.]
}

/// Basalt colours: dry above, darkened by spray near the water.
const DRY_ROCK: u32 = 0x67655f;
const WET_ROCK: u32 = 0x454b4b;

/// The falling water as a sheet of `rows` x `cols` quads, from the lip row
/// `top` (the ribbon's last row, shared exactly) out over the face and down
/// into the pool. `skin` pushes the sheet out from the rock for the streak
/// layer. UVs run across in 4 m and down in 8 m of fall.
pub fn sheet(step: &Step, top: [[f64; 3]; 2], skin: f64) -> Geo {
    let falls = step.kind == Kind::Falls;
    let (rows, cols) = if falls { (16, 6) } else { (6, 4) };
    let widen = if falls { 0.35 } else { 0.15 };
    let bottom = step.pool_y - 0.4;
    let mid = [(top[0][0] + top[1][0]) * 0.5, (top[0][2] + top[1][2]) * 0.5];
    let half = DVec2::new(top[1][0] - mid[0], top[1][2] - mid[1]);
    let mut g = Geo::default();
    for r in 0..=rows {
        let u = r as f64 / rows as f64;
        let out = step.throw * u.sqrt() + skin * u.sqrt().min(1.);
        for c in 0..=cols {
            let f = c as f64 / cols as f64;
            // The lip's corners are the ribbon's own last vertices, exactly.
            let edge = match c {
                0 => Some(top[0]),
                c if c == cols => Some(top[1]),
                _ => None,
            };
            let y_top = edge.map_or(top[0][1] + (top[1][1] - top[0][1]) * f, |e| e[1]);
            let fall = (y_top - bottom) * u;
            let (mut p, mut y) = if r == 0 {
                let p = edge.map_or(
                    DVec2::new(top[0][0], top[0][2]).lerp(DVec2::new(top[1][0], top[1][2]), f),
                    |e| DVec2::new(e[0], e[2]),
                );
                (p, y_top)
            } else {
                let s = (2. * f - 1.) * (1. + widen * u);
                (
                    DVec2::new(mid[0], mid[1]) + half * s + step.dir * out,
                    y_top - fall,
                )
            };
            if r > 0 && r < rows {
                // A broken, ropy surface: the sheet bulges and tears a little.
                let n = hash(r as i64 * 31 + c as i64, (step.face.x * 3.) as i64) - 0.5;
                p += step.dir * (n * 0.6 * u.sqrt());
                y += n * 0.25;
            }
            let span = half.length() * 2. * (1. + widen * u);
            g.vert(
                [p.x, y, p.y],
                [f * span / 4., (y_top - y) / 8.],
                [1., 1., 1., 1.],
            );
        }
    }
    let w = cols as u32 + 1;
    for r in 0..rows as u32 {
        for c in 0..cols as u32 {
            let i = r * w + c;
            g.quad(i, i + 1, i + w, i + w + 1);
        }
    }
    g
}

/// The pool: a flat oval at its surface.
pub fn pool(step: &Step) -> Geo {
    let mut g = Geo::default();
    let side = DVec2::new(-step.dir.y, step.dir.x);
    let c = g.vert(
        [step.centre.x, step.pool_y, step.centre.y],
        [0., 0.],
        [1.; 4],
    );
    for k in 0..=24 {
        let a = k as f64 / 24. * TAU;
        let p = step.centre + step.dir * (a.cos() * step.radii.0) + side * (a.sin() * step.radii.1);
        g.vert([p.x, step.pool_y, p.y], [0., 0.], [1.; 4]);
        if k > 0 {
            g.idx.extend([c, c + k, c + k + 1]);
        }
    }
    g
}

/// Foam spreading from the foot of the fall, thinning to nothing, kept
/// inside the pool. UVs run around (u) and outward (v) so the texture can
/// drift outwards.
pub fn foam(step: &Step) -> Geo {
    let mut g = Geo::default();
    let foot = step.foot();
    let reach = step.radii.0 * 1.6 - step.throw;
    let side = DVec2::new(-step.dir.y, step.dir.x);
    let (rings, around) = (5, 28);
    for r in 0..=rings {
        let f = r as f64 / rings as f64;
        for k in 0..=around {
            let a = k as f64 / around as f64 * TAU;
            let mut p = foot + (step.dir * a.cos() + side * a.sin()) * reach * f;
            // Pull the ring inside the pool's rim.
            for _ in 0..24 {
                if step.in_pool(p, 0.93) {
                    break;
                }
                p = foot + (p - foot) * 0.92;
            }
            let fade = (1. - f).powf(1.3) as f32;
            g.vert(
                [p.x, step.pool_y + 0.06, p.y],
                [k as f64 / around as f64 * 5., (p - foot).length() / 3.],
                [1., 1., 1., fade],
            );
        }
    }
    let w = around as u32 + 1;
    for r in 0..rings as u32 {
        for k in 0..around as u32 {
            let i = r * w + k;
            g.quad(i, i + 1, i + w, i + w + 1);
        }
    }
    g
}

/// A rock prism along `rows` (centre, water surface there, water half-width):
/// a channel notched below the water, banks either side and walls down into
/// the ground. The last row's foot is cut back by `undercut` so the falling
/// water clears the face.
fn rock_run(
    g: &mut Geo,
    rows: &[(DVec2, f64, f64)],
    across: DVec2,
    dir: DVec2,
    bank: f64,
    undercut: f64,
    low: &dyn Fn(f64, f64) -> f64,
) {
    if rows.len() < 2 {
        return;
    }
    let base = g.pos.len() as u32;
    let last = rows.len() - 1;
    for (r, &(c, water, hw)) in rows.iter().enumerate() {
        let inner = water - 0.3;
        let back = if r == last {
            dir * undercut
        } else {
            DVec2::ZERO
        };
        for (k, s) in [-1., -1., -0.95, 0.95, 1., 1.].into_iter().enumerate() {
            let outer = k == 0 || k == 1 || k == 4 || k == 5;
            // Spread the toe into the hillside so the exposed support reads as
            // sloping rock under a narrow ledge.
            let toe = k == 0 || k == 5;
            let rise = (water - low(c.x, c.y)).max(0.);
            let w = if toe {
                hw + bank + 0.65 * rise
            } else if outer {
                hw + bank
            } else {
                hw
            };
            let mut p = c + across * (w * s);
            if outer {
                p += across * (s * 0.6 * jag(p, 1));
            }
            let (y, col) = match k {
                0 | 5 => {
                    p -= back;
                    (low(p.x, p.y) - 2., linear(DRY_ROCK, 0.8 + 0.15 * jag(p, 2)))
                }
                1 | 4 => (
                    inner + 0.55 + 0.35 * jag(p, 3).abs(),
                    linear(DRY_ROCK, 1. + 0.12 * jag(p, 4)),
                ),
                _ => (inner, linear(WET_ROCK, 1.)),
            };
            g.vert([p.x, y, p.y], [0., 0.], col);
        }
    }
    for r in 0..last as u32 {
        let (i, j) = (base + r * 6, base + (r + 1) * 6);
        for k in 0..5 {
            g.quad(i + k, i + k + 1, j + k, j + k + 1);
        }
    }
    // Close both ends; the downstream end is the face the water falls from,
    // its foot pulled back under the lip.
    for i in [base, base + last as u32 * 6] {
        g.idx.extend([
            i,
            i + 1,
            i + 2,
            i,
            i + 2,
            i + 3,
            i,
            i + 3,
            i + 5,
            i + 3,
            i + 4,
            i + 5,
        ]);
    }
}

/// The rim holding the pool: a ring of rock whose top stands over the water
/// except at the outlet, where it dips under the spilling water.
fn rim(g: &mut Geo, step: &Step, low: &dyn Fn(f64, f64) -> f64) {
    let side = DVec2::new(-step.dir.y, step.dir.x);
    let base = g.pos.len() as u32;
    let k_max = 22;
    let thick = 1.6 + 0.15 * step.radii.0;
    for k in 0..=k_max {
        let a = k as f64 / k_max as f64 * TAU;
        let e = step.centre + step.dir * (a.cos() * step.radii.0) + side * (a.sin() * step.radii.1);
        let out = (e - step.centre).normalize_or_zero();
        let o = e + out * (thick * (1. + 0.3 * jag(e, 5)));
        // The outlet sector faces downstream (angle 0).
        let outlet = a.cos() > 0. && (a.sin() * step.radii.1).abs() < step.width * 0.7;
        let top = if outlet {
            step.pool_y - 0.25
        } else {
            step.pool_y + 0.15 + 0.3 * jag(e, 6).abs()
        };
        g.vert(
            [e.x, step.pool_y - 1.5, e.y],
            [0., 0.],
            linear(WET_ROCK, 0.9),
        );
        g.vert([e.x, top, e.y], [0., 0.], linear(WET_ROCK, 1.05));
        g.vert(
            [o.x, (top - 0.55).min(low(o.x, o.y) + 0.25), o.y],
            [0., 0.],
            linear(DRY_ROCK, 0.95 + 0.1 * jag(o, 8)),
        );
        g.vert(
            [o.x, low(o.x, o.y) - 1.5, o.y],
            [0., 0.],
            linear(DRY_ROCK, 0.8),
        );
    }
    for k in 0..k_max as u32 {
        let (i, j) = (base + k * 4, base + (k + 1) * 4);
        for m in 0..3 {
            g.quad(i + m, i + m + 1, j + m, j + m + 1);
        }
    }
}

/// All the rock of one step: the shelf under the shelf water, the pool's
/// rim and the sill under the outlet.
pub fn rock(
    reach: &Reach,
    step: &Step,
    ground: &dyn Fn(f64, f64) -> f64,
    low: &dyn Fn(f64, f64) -> f64,
) -> Geo {
    let mut g = Geo::default();
    let (a, b, len) = (reach.a, reach.b, reach.length());
    let at = |t: f64| {
        let (x, z) = crate::streams::course(a, b, t);
        DVec2::new(x, z)
    };
    let bank = if step.kind == Kind::Falls {
        1.6 + 0.08 * step.drop()
    } else {
        1.1
    };
    let undercut = if step.kind == Kind::Falls {
        (0.1 * step.drop() + 0.4).min(2.5)
    } else {
        0.2
    };
    let n = ((step.face_t - step.lip_t) * len / 2.).ceil().max(1.) as usize;
    let t0 = (step.lip_t - 2. / len).max(0.);
    let shelf: Vec<(DVec2, f64, f64)> = (0..=n)
        .map(|k| {
            let t = t0 + (step.face_t - t0) * k as f64 / n as f64;
            let w = reach.shape(t).map_or(1., |s| s.widen) * reach.width * 0.5;
            (at(t), step.lip_y, w)
        })
        .collect();
    rock_run(
        &mut g,
        &shelf,
        reach.across(),
        step.dir,
        bank,
        undercut,
        low,
    );
    rim(&mut g, step, low);
    // The sill: rock under the water spilling from the outlet.
    let m = ((step.chute_t - step.exit_t) * len / 1.5).ceil().max(1.) as usize;
    let sill: Vec<(DVec2, f64, f64)> = (0..=m)
        .map(|k| {
            let t = step.exit_t + (step.chute_t - step.exit_t) * k as f64 / m as f64;
            let p = at(t);
            let y = reach.shape(t).map_or(ground(p.x, p.y) + LIFT, |s| {
                s.y.max(ground(p.x, p.y) + LIFT)
            });
            (p, y, reach.width * 0.5)
        })
        .collect();
    rock_run(&mut g, &sill, reach.across(), step.dir, 0.9, 0., low);
    g
}

/// Pale streaks over the water spilling from a pool's outlet, so the flow
/// reads at the sill too.
fn chute(reach: &Reach, step: &Step, ground: &dyn Fn(f64, f64) -> f64) -> Geo {
    let mut g = Geo::default();
    let len = reach.length();
    let m = ((step.chute_t - step.exit_t) * len / 1.).ceil().max(1.) as usize;
    let t0 = step.exit_t - 0.6 / len;
    let mut along = 0.;
    let mut prev: Option<DVec2> = None;
    for k in 0..=m {
        let t = t0 + (step.chute_t - t0) * k as f64 / m as f64;
        let Some(r) = row(
            ground,
            reach.a,
            reach.b,
            reach.width * 0.85,
            LIFT + 0.06,
            t,
            reach.shape(t),
        ) else {
            continue;
        };
        let c = DVec2::new((r[0][0] + r[1][0]) * 0.5, (r[0][2] + r[1][2]) * 0.5);
        along += prev.map_or(0., |p| p.distance(c));
        prev = Some(c);
        let fade = (1. - k as f32 / m as f32).powf(0.6);
        for (s, e) in r.iter().enumerate() {
            g.vert(
                *e,
                [s as f64 * reach.width / 4., along / 8.],
                [1., 1., 1., fade],
            );
        }
    }
    let rows = g.pos.len() as u32 / 2;
    for r in 0..rows.saturating_sub(1) {
        let i = r * 2;
        g.quad(i, i + 1, i + 2, i + 3);
    }
    g
}

/// Picture of a falls site for the capture flag and the report.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub kind: Kind,
    pub pool: Vec3,
    pub face: Vec3,
    pub dir: Vec2,
    pub drop: f32,
}

/// The sites drawn, waterfalls first (biggest first), then cascade steps.
#[derive(Resource, Default)]
pub struct Sites(pub Vec<Site>);

impl Sites {
    pub(crate) fn landmarks(&self) -> impl Iterator<Item = (String, &Site)> {
        self.0
            .iter()
            .take_while(|site| site.kind == Kind::Falls)
            .enumerate()
            .map(|(index, site)| (format!("Waterfall {}", index + 1), site))
    }
}

impl Site {
    pub(crate) fn shot(&self, span: f32) -> (Vec3, f32, f32) {
        // Centre the drop below the toolbar and look upstream from one side.
        let mut aim = self.pool.lerp(self.face, 0.5);
        if span < 150. {
            aim.y += span * 0.07;
        }
        let yaw = self.dir.x.atan2(self.dir.y) + 0.75;
        let tilt = if span < 150. { 0.42 } else { 0.7 };
        (aim, yaw, tilt)
    }

    pub(crate) fn frame(&self, v: &mut crate::View, span: f32) {
        let (aim, yaw, tilt) = self.shot(span);
        v.aim = aim;
        v.focus = aim;
        v.zoom = span;
        v.span = span;
        v.yaw = yaw;
        v.tilt = tilt;
    }
}

pub fn sites(plan: &[Reach]) -> Vec<Site> {
    let mut out: Vec<Site> = plan
        .iter()
        .flat_map(|r| &r.steps)
        .map(|s| Site {
            kind: s.kind,
            pool: Vec3::new(s.centre.x as f32, s.pool_y as f32, s.centre.y as f32),
            face: Vec3::new(s.face.x as f32, s.lip_y as f32, s.face.y as f32),
            dir: Vec2::new(s.dir.x as f32, s.dir.y as f32),
            drop: s.drop() as f32,
        })
        .collect();
    out.sort_by(|a, b| {
        (a.kind != Kind::Falls)
            .cmp(&(b.kind != Kind::Falls))
            .then(b.drop.total_cmp(&a.drop))
    });
    out
}

/// Materials the flow animates.
#[derive(Resource)]
pub struct Looks {
    sheet: Handle<StandardMaterial>,
    streak: Handle<StandardMaterial>,
    foam: Handle<StandardMaterial>,
}

/// A puff of spray at the foot of a fall, looping up and out.
#[derive(Component)]
pub struct Spray {
    at: Vec3,
    out: Vec3,
    rise: f32,
    size: f32,
    phase: f32,
    period: f32,
}

/// A tileable RGBA texture (sRGB) with a full mip chain, from `f(u, v)`.
fn texture(n: usize, f: impl Fn(f64, f64) -> [f64; 4]) -> Image {
    let mut level: Vec<[f64; 4]> = (0..n * n)
        .map(|i| f((i % n) as f64 / n as f64, (i / n) as f64 / n as f64))
        .collect();
    let (mut data, mut size, mut levels) = (vec![], n, 0);
    loop {
        for p in &level {
            data.extend(p.map(|c| (c.clamp(0., 1.) * 255.).round() as u8));
        }
        levels += 1;
        if size == 1 {
            break;
        }
        let half = size / 2;
        level = (0..half * half)
            .map(|i| {
                let (x, y) = (i % half, i / half);
                let mut acc = [0.; 4];
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let p = level[(2 * y + dy) * size + 2 * x + dx];
                    for k in 0..4 {
                        acc[k] += p[k] * 0.25;
                    }
                }
                acc
            })
            .collect();
        size = half;
    }
    let mut image = Image::new(
        Extent3d {
            width: n as u32,
            height: n as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data[..n * n * 4].to_vec(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = levels;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 4,
        ..default()
    });
    image
}

/// Periodic noise in 0..1 over u (period 1): a sum of whole-number sines.
fn wave(u: f64, salt: f64) -> f64 {
    let s = [(3., 0.5), (7., 0.3), (13., 0.2), (23., 0.12)]
        .iter()
        .enumerate()
        .map(|(k, &(f, a))| a * (TAU * (f * u + salt * (k as f64 + 1.) * 0.37)).sin())
        .sum::<f64>();
    (s / 1.12 * 0.5 + 0.5).clamp(0., 1.)
}

fn srgb(c: u32) -> [f64; 3] {
    [(c >> 16) & 255, (c >> 8) & 255, c & 255].map(|v| v as f64 / 255.)
}

fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// The body of the falling water: stream teal broken by paler ropes.
fn sheet_texture() -> Image {
    let (water, foam) = (
        srgb(crate::style::FRESH_WATER),
        srgb(crate::style::SEA_FOAM),
    );
    texture(128, |u, v| {
        let rope = wave(u, 0.2);
        let pulse = 0.5 + 0.5 * (TAU * (2. * v + 1.7 * wave(u, 0.9))).sin();
        let b = (0.58 + 0.39 * rope * (0.55 + 0.45 * pulse)).clamp(0., 1.);
        let c = [0, 1, 2].map(|k| water[k] + (foam[k] - water[k]) * b);
        [c[0], c[1], c[2], 0.9 + 0.1 * b]
    })
}

/// Pale streaks racing down over the body.
fn streak_texture() -> Image {
    let foam = srgb(crate::style::SEA_FOAM);
    texture(128, |u, v| {
        let lane = smooth(0.58, 0.82, wave(u, 2.1));
        let dash = smooth(
            0.35,
            0.85,
            0.5 + 0.5 * (TAU * (3. * v + 2.3 * wave(u, 4.4))).sin(),
        );
        [foam[0], foam[1], foam[2], 0.85 * lane * dash]
    })
}

/// Blotchy foam: clumps and lace.
fn foam_texture() -> Image {
    let foam = srgb(crate::style::SEA_FOAM);
    texture(128, |u, v| {
        let mut s = 0.;
        for (k, (i, j)) in [
            (1., 2.),
            (3., -1.),
            (2., 5.),
            (-4., 3.),
            (7., 2.),
            (5., -6.),
        ]
        .into_iter()
        .enumerate()
        {
            s += (TAU * (i * u + j * v + k as f64 * 0.31)).sin() / (1. + k as f64 * 0.35);
        }
        let n = s / 4.2 * 0.5 + 0.5;
        [foam[0], foam[1], foam[2], 0.95 * smooth(0.42, 0.68, n)]
    })
}

/// Lay the rock, pools, falling water, foam and spray of every step.
#[allow(clippy::too_many_arguments)]
pub fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    plan: &[Reach],
    ground: &dyn Fn(f64, f64) -> f64,
    low: &dyn Fn(f64, f64) -> f64,
) {
    if plan.is_empty() {
        return;
    }
    let see_through = |texture: Option<Handle<Image>>, roughness: f32| StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: texture,
        perceptual_roughness: roughness,
        reflectance: 0.4,
        alpha_mode: AlphaMode::Blend,
        double_sided: true,
        cull_mode: None,
        ..default()
    };
    let sheet_mat = materials.add(StandardMaterial {
        unlit: true,
        ..see_through(Some(images.add(sheet_texture())), 0.3)
    });
    let streak_mat = materials.add(see_through(Some(images.add(streak_texture())), 0.5));
    let foam_mat = materials.add(see_through(Some(images.add(foam_texture())), 0.9));
    // Plunge pools are deeper than the stream: its teal sinking toward the sea's slate.
    let deep = Color::from(
        crate::style::raw(crate::style::FRESH_WATER)
            .to_srgba()
            .mix(&crate::style::raw(crate::style::SEA_DEEP).to_srgba(), 0.55),
    )
    .with_alpha(0.95);
    let pool_mat = materials.add(StandardMaterial {
        base_color: deep,
        perceptual_roughness: 0.12,
        reflectance: 0.6,
        alpha_mode: AlphaMode::Blend,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    let rock_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.95,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    let puff_mesh = meshes.add(Sphere::new(1.).mesh().ico(2).expect("ico sphere"));
    let boulder = meshes.add(Sphere::new(1.).mesh().ico(0).expect("ico sphere"));
    let boulder_mat = materials.add(StandardMaterial {
        base_color: crate::style::color(DRY_ROCK),
        perceptual_roughness: 0.95,
        ..default()
    });
    let foam_colour = crate::style::raw(crate::style::SEA_FOAM);
    for reach in plan {
        for step in &reach.steps {
            let anchor = Vec3::new(
                step.centre.x as f32,
                step.pool_y as f32,
                step.centre.y as f32,
            );
            let mut put =
                |geo: Geo, flat: bool, mat: &Handle<StandardMaterial>, at: Vec3, shadow: bool| {
                    let Some(mesh) = geo.mesh(at, flat) else {
                        return;
                    };
                    let mut e = commands.spawn((
                        Mesh3d(meshes.add(mesh)),
                        MeshMaterial3d(mat.clone()),
                        Transform::from_translation(at),
                    ));
                    if !shadow {
                        e.insert((NotShadowCaster, NotShadowReceiver));
                    }
                };
            put(
                rock(reach, step, ground, low),
                true,
                &rock_mat,
                anchor,
                true,
            );
            put(pool(step), false, &pool_mat, anchor, false);
            let lift = Vec3::Y * 0.06;
            put(foam(step), false, &foam_mat, anchor + lift, false);
            let top = row(
                ground,
                reach.a,
                reach.b,
                reach.width,
                LIFT,
                step.face_t,
                reach.shape(step.face_t),
            )
            .expect("a shaped row is always drawn");
            let foot = step.foot();
            let face_at = Vec3::new(
                foot.x as f32,
                (step.lip_y + step.pool_y) as f32 * 0.5,
                foot.y as f32,
            );
            put(sheet(step, top, 0.), false, &sheet_mat, face_at, false);
            let out = Vec3::new(step.dir.x as f32, 0., step.dir.y as f32);
            put(
                sheet(step, top, 0.25),
                false,
                &streak_mat,
                face_at + out * 0.3,
                false,
            );
            put(
                chute(reach, step, ground),
                false,
                &streak_mat,
                anchor + out * (step.radii.0 as f32) + lift,
                false,
            );
            // Spray rising off the foot, and boulders strewn round the pool.
            let falls = step.kind == Kind::Falls;
            let drop = step.drop() as f32;
            let foot3 = Vec3::new(foot.x as f32, step.pool_y as f32, foot.y as f32);
            let side = Vec3::new(-step.dir.y as f32, 0., step.dir.x as f32);
            let puffs = if falls { 8 } else { 3 };
            for k in 0..puffs {
                let h = hash(k, (step.face.x * 7.) as i64) as f32;
                let spread = (h - 0.5) * step.width as f32 * 0.9;
                commands.spawn((
                    Mesh3d(puff_mesh.clone()),
                    MeshMaterial3d(materials.add(StandardMaterial {
                        base_color: foam_colour.with_alpha(0.),
                        perceptual_roughness: 1.,
                        alpha_mode: AlphaMode::Blend,
                        ..default()
                    })),
                    Transform::from_translation(foot3),
                    Spray {
                        at: foot3 + side * spread,
                        out: out * (0.6 + 1.6 * h) + side * spread * 0.3,
                        rise: if falls { 2.5 + 0.22 * drop } else { 1.2 },
                        size: if falls {
                            0.85 + 0.025 * drop + 0.12 * step.width as f32
                        } else {
                            0.6
                        },
                        phase: k as f32 / puffs as f32 + 0.13 * h,
                        period: 2.2 + 1.3 * h,
                    },
                    NotShadowCaster,
                    NotShadowReceiver,
                ));
            }
            let stones = if falls { 7 } else { 3 };
            let flank = Vec2::new(-step.dir.y as f32, step.dir.x as f32);
            for k in 0..stones {
                let h = hash(k + 100, (step.face.y * 5.) as i64);
                // Either side of the pool and below the outlet, never in the fall.
                let a = 0.7 + h * 1.8;
                let a = if k % 2 == 0 { a } else { -a };
                let e = step.centre
                    + step.dir * (a.cos() * (step.radii.0 + 1.5))
                    + DVec2::new(flank.x as f64, flank.y as f64) * (a.sin() * (step.radii.1 + 1.5));
                let size = (if falls { 1.2 } else { 0.7 }) * (0.7 + 0.8 * hash(k, 7) as f32);
                let y = ground(e.x, e.y) as f32 + size * 0.15;
                commands.spawn((
                    Mesh3d(boulder.clone()),
                    MeshMaterial3d(boulder_mat.clone()),
                    Transform::from_xyz(e.x as f32, y, e.y as f32)
                        .with_rotation(Quat::from_euler(
                            EulerRot::YXZ,
                            h as f32 * 6.3,
                            0.4 * h as f32,
                            0.3,
                        ))
                        .with_scale(Vec3::new(size * 1.3, size * 0.8, size)),
                ));
            }
        }
    }
    commands.insert_resource(Looks {
        sheet: sheet_mat,
        streak: streak_mat,
        foam: foam_mat,
    });
}

/// Move the water: the sheet and its streaks pour down, the foam drifts
/// outward, the spray billows. Everything runs on the preview's visual clock,
/// so it all holds still while the island is paused.
pub fn flow(
    time: Res<Time>,
    feed: Res<crate::Feed>,
    looks: Option<Res<Looks>>,
    mut clock: Local<crate::scene::SwayClock>,
    mut drawn: Local<Option<f32>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut puffs: Query<(&Spray, &mut Transform, &MeshMaterial3d<StandardMaterial>)>,
) {
    let Some(looks) = looks else {
        return;
    };
    let now = clock.tick(feed.view.visual_time(), feed.view.speed, time.delta_secs());
    if *drawn == Some(now) {
        return;
    }
    *drawn = Some(now);
    for (handle, v, u) in [
        (&looks.sheet, 0.85, 0.),
        (&looks.streak, 2.15, 0.03),
        (&looks.foam, 0.1, 0.02),
    ] {
        if let Some(m) = materials.get_mut(handle) {
            m.uv_transform = Affine2::from_translation(Vec2::new(
                (now * u * 0.7).sin() * 0.2 * u.signum(),
                -now * v,
            ));
        }
    }
    for (s, mut tr, mat) in &mut puffs {
        let c = (now / s.period + s.phase).fract();
        tr.translation = s.at + Vec3::Y * (s.rise * c) + s.out * c;
        tr.scale = Vec3::splat(s.size * (0.45 + 0.95 * c));
        if let Some(m) = materials.get_mut(&mat.0) {
            let alpha = 0.42 * (c * 5.).min(1.) * (1. - c);
            m.base_color.set_alpha(alpha);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A profile every `DS` metres: flat, then `drop` metres over `run`
    /// metres, then a gentle fall, as on a hillside with a rock step.
    fn stepped(flat: usize, drop: f64, run: f64, after: usize) -> Vec<f64> {
        let mut h = vec![200.; flat];
        let n = (run / DS).ceil() as usize;
        for k in 1..=n {
            h.push(200. - drop * k as f64 / n as f64);
        }
        let base = *h.last().unwrap();
        for k in 1..=after {
            h.push(base - 0.05 * DS * k as f64);
        }
        h
    }

    #[test]
    fn waterfall_site_found_on_a_steep_profile() {
        let h = stepped(20, 16., 20., 30);
        let cuts = find_steps(&h, &Spec::new(Kind::Falls, 4.));
        assert_eq!(cuts.len(), 1, "{cuts:?}");
        let c = cuts[0];
        assert!(c.drop >= 7., "{c:?}");
        assert!(c.lip >= 18 && c.lip <= 21, "{c:?}");
        assert!(c.face > c.lip && c.exit > c.face && c.exit < h.len() - 1);
        // The ground under the shelf never stands over the lip.
        assert!(h[c.lip..=c.face].iter().all(|&y| y <= h[c.lip] + HUMP));
    }

    #[test]
    fn waterfall_not_placed_on_a_gentle_profile() {
        let h: Vec<f64> = (0..70).map(|k| 200. - 0.05 * DS * k as f64).collect();
        for kind in [Kind::Falls, Kind::Cascade] {
            assert!(find_steps(&h, &Spec::new(kind, 4.)).is_empty(), "{kind:?}");
        }
    }

    #[test]
    fn waterfall_not_placed_on_an_uphill_profile() {
        let mut h = stepped(20, 16., 20., 30);
        h.reverse();
        for kind in [Kind::Falls, Kind::Cascade] {
            assert!(find_steps(&h, &Spec::new(kind, 4.)).is_empty(), "{kind:?}");
        }
        // A drop that runs into rising ground has nowhere to pool.
        let mut h = stepped(20, 16., 20., 0);
        let end = h[h.len() - 1];
        h.extend((1..30).map(|k| end + 0.4 * DS * k as f64));
        assert!(find_steps(&h, &Spec::new(Kind::Falls, 4.)).is_empty());
    }

    #[test]
    fn waterfall_cascade_steps_stay_apart_and_in_the_segment() {
        // Three short drops on one channel: a stepped cascade.
        let mut h = vec![120.; 8];
        for _ in 0..3 {
            let top = *h.last().unwrap();
            h.extend((1..=2).map(|k| top - 1.6 * k as f64));
            let base = *h.last().unwrap();
            h.extend((1..=8).map(|k| base - 0.15 * k as f64));
        }
        let end = h[h.len() - 1];
        h.extend((1..=4).map(|k| end - 0.1 * k as f64));
        let spec = Spec::new(Kind::Cascade, 3.);
        let cuts = find_steps(&h, &spec);
        assert!(cuts.len() >= 2, "{cuts:?}");
        for w in cuts.windows(2) {
            assert!(w[0].exit < w[1].lip, "{w:?}");
        }
        assert!(cuts.iter().all(|c| c.lip >= 1 && c.exit < h.len() - 1));
    }

    /// Ground for a channel running east: a hillside with a 16 m rock step
    /// at x = 100..120, gentle above and below.
    fn hill(x: f64, _z: f64) -> f64 {
        if x < 100. {
            220. - 0.03 * x
        } else if x < 120. {
            217. - 0.8 * (x - 100.)
        } else {
            201. - 0.06 * (x - 120.)
        }
    }

    fn segments() -> Vec<Segment> {
        vec![
            Segment {
                a: (0., 0.),
                b: (240., 0.),
                cells: 90,
                width: 4.,
            },
            Segment {
                a: (0., 900.),
                b: (240., 900.),
                cells: 40,
                width: 3.,
            },
        ]
    }

    #[test]
    fn waterfall_placement_is_deterministic() {
        let segs = segments();
        let one = plan(&segs, &hill, &|_, _| true);
        let two = plan(&segs, &hill, &|_, _| true);
        assert_eq!(one, two);
        assert!(
            one.iter()
                .any(|r| r.steps.iter().any(|s| s.kind == Kind::Falls))
        );
        let s = &one[0].steps[0];
        assert!(s.drop() > 8., "{s:?}");
        assert!((95. ..125.).contains(&s.face.x), "{s:?}");
        // Blocked ground gets no falls at all.
        assert!(plan(&segs, &hill, &|_, _| false).is_empty());
        // Gentle ground gets none either.
        assert!(plan(&segs, &|x, _| 220. - 0.03 * x, &|_, _| true).is_empty());
    }

    #[test]
    fn waterfall_ribbon_meets_the_lip_and_rejoins_in_the_pool() {
        let plan = plan(&segments(), &hill, &|_, _| true);
        let reach = plan
            .iter()
            .find(|r| r.steps.iter().any(|s| s.kind == Kind::Falls))
            .unwrap();
        let step = &reach.steps[0];
        let rows_of = |ts: &[f64]| -> Vec<[[f64; 3]; 2]> {
            ts.iter()
                .filter_map(|&t| {
                    row(
                        &hill,
                        reach.a,
                        reach.b,
                        reach.width,
                        LIFT,
                        t,
                        reach.shape(t),
                    )
                })
                .collect()
        };
        let spans = reach.spans();
        assert_eq!(spans.len(), reach.steps.len() + 1);
        // The segment's ends are where a plain ribbon puts them, so the
        // neighbouring channels still join.
        for (t, span_row) in [
            (0., rows_of(&spans[0])[0]),
            (1., *rows_of(spans.last().unwrap()).last().unwrap()),
        ] {
            assert_eq!(
                Some(span_row),
                row(&hill, reach.a, reach.b, reach.width, LIFT, t, None)
            );
        }
        // The upstream ribbon ends exactly on the sheet's top edge.
        let upstream = rows_of(&spans[0]);
        let lip = *upstream.last().unwrap();
        let sheet = sheet(step, lip, 0.);
        let cols = 7;
        for (k, e) in lip.iter().enumerate() {
            let p = sheet.pos[k * (cols - 1)];
            assert_eq!(p, e.map(|v| v as f32), "lip corner {k}");
        }
        // The shelf water is level and the ground under it no higher.
        let flat: Vec<_> = upstream
            .iter()
            .filter(|r| (r[0][1] - step.lip_y).abs() < 1e-9)
            .collect();
        assert!(flat.len() >= 3);
        // The sheet falls below the pool's surface inside the pool, clear of the face.
        let n = sheet.pos.len();
        for p in &sheet.pos[n - cols..] {
            let q = DVec2::new(p[0] as f64, p[2] as f64);
            assert!((p[1] as f64) < step.pool_y, "{p:?}");
            assert!(step.in_pool(q, 1.), "{p:?}");
            assert!((q - step.face).dot(step.dir) > 0.5, "{p:?}");
        }
        // The downstream ribbon starts inside the pool just under its surface,
        // and no ribbon row lies between the face and the pool.
        let downstream = rows_of(&spans[1]);
        let first = downstream[0];
        for e in first {
            assert!(step.in_pool(DVec2::new(e[0], e[2]), 1.), "{e:?}");
            assert!((e[1] - step.pool_y).abs() <= SINK + 1e-9, "{e:?}");
        }
        for span in &spans {
            assert!(
                span.iter()
                    .all(|&t| t <= step.face_t + 1e-9 || t >= step.open_t - 1e-9)
            );
        }
        // Every row past the outlet steps down or follows the ground: the
        // spill rejoins the channel without climbing.
        for w in downstream.windows(2) {
            let mid = |r: &[[f64; 3]; 2]| (r[0][1] + r[1][1]) * 0.5;
            assert!(mid(&w[1]) <= mid(&w[0]) + 0.05, "{w:?}");
        }
        // Foam stays inside the pool.
        for p in foam(step).pos {
            assert!(
                step.in_pool(DVec2::new(p[0] as f64, p[2] as f64), 0.95),
                "{p:?}"
            );
        }
    }

    #[test]
    fn waterfall_free_reach_keeps_the_plain_ribbon() {
        let reach = Reach {
            a: (0., 0.),
            b: (200., 50.),
            width: 3.,
            steps: vec![],
        };
        let spans = reach.spans();
        assert_eq!(spans.len(), 1);
        let steps = (reach.length() / 8.).ceil() as usize;
        let want: Vec<f64> = (0..=steps).map(|k| k as f64 / steps as f64).collect();
        assert_eq!(spans[0], want);
        assert!((0..=10).all(|k| reach.shape(k as f64 / 10.).is_none()));
    }

    #[test]
    fn waterfall_default_island_has_falls_and_cascades() {
        let sim = sim_core::Sim::new(42, sim_core::VILLAGE);
        let ground = crate::terrain::Surface::new(42, &sim.state().data, sim.drainage());
        let surface = |x: f64, z: f64| crate::terrain::surface(&ground, x, z);
        let segs: Vec<Segment> = sim
            .drainage()
            .channels()
            .filter(|c| c.2 >= crate::streams::MIN_CELLS)
            .map(|(a, b, cells)| Segment {
                a,
                b,
                cells,
                width: crate::streams::width(cells),
            })
            .collect();
        let one = plan(&segs, &surface, &|_, _| true);
        let found = sites(&one);
        for s in &found {
            println!(
                "{:?} drop {:.1} m at x {:.0} z {:.0}",
                s.kind, s.drop, s.pool.x, s.pool.z
            );
        }
        assert!(found.iter().any(|s| s.kind == Kind::Falls), "no waterfall");
        assert!(found.iter().filter(|s| s.kind == Kind::Cascade).count() >= 2);
        assert_eq!(one, plan(&segs, &surface, &|_, _| true));
    }
}
