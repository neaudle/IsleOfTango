//! Seeded, render-only Aleutian heath. No plants become inventory or path obstacles.
use super::{CELL, X0, Y0};
use bevy::{asset::RenderAssetUsages, light::NotShadowCaster, mesh::PrimitiveTopology, prelude::*};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Plant {
    p: Vec3,
    form: usize,
    roll: f32,
    scale: f32,
    /// Drawn in full: every cushion, sprig and blade. Plants round a
    /// settlement always are; the open country is while the budget lasts.
    rich: bool,
}

fn roll(seed: u64, x: usize, z: usize, salt: u64) -> f32 {
    let mut v = seed
        ^ (x as u64).wrapping_mul(0x9e3779b97f4a7c15)
        ^ (z as u64).wrapping_mul(0xd1b54a32d192ed03)
        ^ salt;
    v = (v ^ (v >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    v = (v ^ (v >> 27)).wrapping_mul(0x94d049bb133111eb);
    ((v ^ (v >> 31)) >> 40) as f32 / 16_777_216.
}

/// Smooth, seeded moisture at twice the ground-cell spacing. Interpolating
/// the coarse field keeps stands broad without drawing square 80 m edges.
fn moisture(seed: u64, i: usize, j: usize) -> f32 {
    let (x, z) = ((i as f32 + 0.5) * 0.5, (j as f32 + 0.5) * 0.5);
    let (a, b) = (x.floor() as usize, z.floor() as usize);
    let (u, v) = (x - a as f32, z - b as f32);
    let top = roll(seed, a, b, 31) * (1. - u) + roll(seed, a + 1, b, 31) * u;
    let bottom = roll(seed, a, b + 1, 31) * (1. - u) + roll(seed, a + 1, b + 1, 31) * u;
    top * (1. - v) + bottom * v
}

// The renderer's cell is split from lower-right to upper-left, not bilinear.
fn sample(y: [f32; 4], x: f32, z: f32) -> f32 {
    if x + z <= 1. {
        y[0] + (y[1] - y[0]) * x + (y[2] - y[0]) * z
    } else {
        y[3] + (y[1] - y[3]) * (1. - z) + (y[2] - y[3]) * (1. - x)
    }
}

fn scatter(
    seed: u64,
    nx: usize,
    ny: usize,
    pos: &[[f32; 3]],
    green: &[f32],
    land: &[bool],
    accepts: impl Fn(Vec2) -> bool,
) -> Vec<Plant> {
    let mut plants = Vec::new();
    for j in 0..ny - 1 {
        for i in 0..nx - 1 {
            let a = j * nx + i;
            let c = [a, a + 1, a + nx, a + nx + 1];
            if c.iter().any(|&k| !land[k] || green[k] < 0.25) {
                continue;
            }
            let y = c.map(|k| pos[k][1]);
            let span = y.into_iter().fold(f32::NEG_INFINITY, f32::max)
                - y.into_iter().fold(f32::INFINITY, f32::min);
            if span > CELL as f32 * 0.62 {
                continue;
            }
            // Moisture makes broad stands, not one evenly dotted lawn. The
            // old 3.5–27.5% gate left only a couple of visible clumps per
            // hectare; six chances per cell at this gentler gradient make
            // the moor read as heath without turning it into a lawn.
            let wet = moisture(seed, i, j);
            let density = 0.14 + 0.36 * wet * wet;
            if roll(seed, i, j, 97) > density {
                continue;
            }
            let dominant = if wet > 0.61 { 0 } else { 1 };
            for k in 0..6 {
                let salt = 101 + k * 13;
                let (x, z) = (
                    0.12 + 0.76 * roll(seed, i, j, salt),
                    0.12 + 0.76 * roll(seed, i, j, salt + 1),
                );
                let at = Vec2::new(pos[a][0] + x * CELL as f32, pos[a][2] + z * CELL as f32);
                if !accepts(at) {
                    continue;
                }
                let mix = roll(seed, i, j, salt + 2);
                let form = if mix < 0.08 {
                    2
                } else if mix < 0.24 {
                    1 - dominant
                } else {
                    dominant
                };
                plants.push(Plant {
                    p: Vec3::new(at.x, sample(y, x, z) - 0.12, at.y),
                    form,
                    roll: roll(seed, i, j, salt + 3) * std::f32::consts::TAU,
                    scale: 0.7 + roll(seed, i, j, salt + 4) * 0.7,
                    rich: false,
                });
            }
        }
    }
    plants
}

/// What a triangle of the heath is, which decides how the year colours it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    /// Crowberry mounds: vertex colour is light and shade, the material the
    /// day's shrub colour.
    Shrub,
    /// Grass fans, likewise with the day's grass colour.
    Blade,
    /// Basalt, the same all year.
    Stone,
    /// Petals above some fans, shown only while the flowers are out.
    Petal,
}

#[derive(Default)]
struct Geometry {
    p: Vec<[f32; 3]>,
    n: Vec<[f32; 3]>,
    c: Vec<[f32; 4]>,
}

impl Geometry {
    /// A flat facet. Its normal is turned to the sky: every facet here is
    /// seen from above and lit from above, whichever way it was wound.
    fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, rgb: [[f32; 4]; 3]) {
        let mut n = (b - a).cross(c - a).normalize_or_zero();
        if n.y < 0. {
            n = -n;
        }
        self.round(a, b, c, [n; 3], rgb);
    }
    /// A facet of a rounded surface, shaded by the normals given.
    fn round(&mut self, a: Vec3, b: Vec3, c: Vec3, n: [Vec3; 3], rgb: [[f32; 4]; 3]) {
        self.p.extend([a.to_array(), b.to_array(), c.to_array()]);
        self.n.extend(n.map(|v| v.to_array()));
        self.c.extend(rgb);
    }
}

fn grey(v: f32) -> [f32; 4] {
    [v, v, v, 1.]
}

/// Where the weather comes from most days: the south-west. Everything
/// that grows here has been combed toward the north-east by it.
const DOWNWIND: Vec3 = Vec3::new(0.82, 0., -0.57);

/// A repeatable number in 0..1 for the `k`th detail of one plant.
fn fleck(roll: f32, k: usize) -> f32 {
    ((roll * 12.9898 + k as f32 * 78.233).sin() * 43_758.547).fract().abs()
}

/// One cushion of a heath mat: a low lumpy dome, dark at the skirt where
/// the stems show and lit on the crown.
fn cushion(
    out: &mut Geometry,
    at: Vec3,
    radius: Vec2,
    height: f32,
    turn: f32,
    tint: [f32; 3],
    sides: usize,
    sprigs: usize,
) {
    let lump = |k: usize| 0.88 + 0.24 * fleck(turn + tint[0], k);
    let ring = |j: usize, share: f32, lift: f32| {
        let a = turn + std::f32::consts::TAU * j as f32 / sides as f32;
        let wide = share * lump(j % sides + if share < 1. { sides } else { 0 });
        let flat = Vec3::new(a.cos() * radius.x * wide, 0., a.sin() * radius.y * wide);
        // Longer on the lee side: the wind has laid the mat over.
        let p = at + flat + DOWNWIND * flat.dot(DOWNWIND).max(0.) * 0.45 + Vec3::Y * height * lift;
        let n = Vec3::new(a.cos() / radius.x, (1. - lift) * 0.4 / height + lift * 3., a.sin() / radius.y)
            .normalize_or_zero();
        (p, n)
    };
    let crown = at + DOWNWIND * radius.x * 0.12 + Vec3::Y * height;
    let lit = |v: f32| [tint[0] * v, tint[1] * v, tint[2] * v, 1.];
    for j in 0..sides {
        let (a0, n0) = ring(j, 1., -0.25);
        let (a1, n1) = ring(j + 1, 1., -0.25);
        let (b0, m0) = ring(j, 0.62, 0.72);
        let (b1, m1) = ring(j + 1, 0.62, 0.72);
        // Each facet a little lighter or darker than the next, the way
        // leaves and the gaps between them catch the day.
        let dapple = |k: usize| 0.92 + 0.16 * fleck(turn, 200 + j * 3 + k);
        let (skirt, flank, top) = (lit(0.8 * dapple(0)), lit(0.95 * dapple(1)), lit(1.06 * dapple(2)));
        if sprigs == 0 {
            // Seen from a hillside away: one low fan.
            out.round(a0, crown, a1, [n0, Vec3::Y, n1], [skirt, top, skirt]);
            continue;
        }
        out.round(a0, b0, a1, [n0, m0, n1], [skirt, flank, skirt]);
        out.round(a1, b0, b1, [n1, m0, m1], [skirt, flank, flank]);
        out.round(b0, crown, b1, [m0, Vec3::Y, m1], [flank, top, flank]);
    }
    // Sprigs standing out of the cushion, so its edge is leaf and not a
    // pebble's outline.
    for s in 0..sprigs {
        let a = turn + 2.39996 * s as f32;
        let share = ((s as f32 + 0.6) / sprigs as f32).sqrt();
        let flat = Vec3::new(a.cos() * radius.x, 0., a.sin() * radius.y) * share * 0.92;
        let foot = at + flat + Vec3::Y * height * (1. - share * share) * 0.8;
        let across = Vec3::new(-a.sin(), 0., a.cos()) * radius.x * 0.2;
        let reach = radius.x * (0.16 + 0.14 * fleck(turn, 300 + s));
        let tip = foot + Vec3::Y * reach + flat.normalize_or_zero() * reach * 0.9 + DOWNWIND * reach * 0.6;
        let shade = if s % 3 == 0 { 0.92 } else { 1.22 };
        // Lit like the cushion it stands in, not as a blade of its own:
        // facing away from the sun it showed as a row of black thorns.
        let up = (Vec3::Y + flat.normalize_or_zero() * 0.4).normalize();
        let tones = [lit(shade * 0.86), lit(shade * 0.86), lit(shade)];
        out.round(foot - across, foot + across, tip, [up; 3], tones);
    }
}

/// A basalt boulder: a twelve-cornered lump, pushed in and out at each
/// corner, part buried, with lichen on the faces that look at the sky.
fn boulder(out: &mut Geometry, at: Vec3, size: Vec3, roll: f32) {
    const T: f32 = 1.618_034;
    const CORNERS: [[f32; 3]; 12] = [
        [-1., T, 0.], [1., T, 0.], [-1., -T, 0.], [1., -T, 0.],
        [0., -1., T], [0., 1., T], [0., -1., -T], [0., 1., -T],
        [T, 0., -1.], [T, 0., 1.], [-T, 0., -1.], [-T, 0., 1.],
    ];
    const FACES: [[usize; 3]; 20] = [
        [0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11],
        [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8],
        [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9],
        [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1],
    ];
    let spin = Quat::from_rotation_y(roll) * Quat::from_rotation_x(fleck(roll, 40) * 0.9);
    let corner: [Vec3; 12] = std::array::from_fn(|k| {
        let v = spin * (Vec3::from(CORNERS[k]) / 1.902) * (0.74 + 0.5 * fleck(roll, k));
        at + v * size + Vec3::Y * size.y * 0.42
    });
    let rgb = |hex| crate::scene::color(hex).to_linear().to_f32_array();
    for (f, [a, b, c]) in FACES.into_iter().enumerate() {
        let (a, b, c) = (corner[a], corner[b], corner[c]);
        let up = (b - a).cross(c - a).normalize_or_zero().y.abs();
        let lichen = fleck(roll, 60 + f);
        let face = if up > 0.6 && lichen < 0.5 {
            // Map lichen and the grey crust beside it.
            rgb([0x8f957d, 0xa39a6a, 0x9a9c92][f % 3])
        } else if up > 0.5 {
            rgb([0x6b676a, 0x76726f, 0x625f66][f % 3])
        } else {
            rgb([0x47454b, 0x504d52, 0x3d3b42][f % 3])
        };
        out.tri(a, b, c, [face; 3]);
    }
}

/// How strongly heath has taken a spot round a settlement, 0 to 1: a
/// smooth field some thirty metres across, so stands have soft edges.
fn stand(seed: u64, at: Vec2) -> f32 {
    let p = at / 15. + Vec2::splat(4096.);
    let (cell, f) = (p.floor(), p.fract());
    let f = f * f * (Vec2::splat(3.) - 2. * f);
    let corner = |dx: f32, dz: f32| roll(seed, (cell.x + dx) as usize, (cell.y + dz) as usize, 908);
    let near = corner(0., 0.) * (1. - f.x) + corner(1., 0.) * f.x;
    let far = corner(0., 1.) * (1. - f.x) + corner(1., 1.) * f.x;
    near * (1. - f.y) + far * f.y
}

/// Cushions in a mat, sides to each, and sprigs standing out of each.
fn mat_detail(rich: bool, roll: f32) -> (usize, usize, usize) {
    if rich {
        (3 + (fleck(roll, 9) * 3.) as usize, 7, 6)
    } else {
        (2, 5, 0)
    }
}

fn blade_count(rich: bool) -> usize {
    if rich { 12 } else { 4 }
}

/// Triangles one plant is drawn with. Out in the open country a cushion
/// is a single low fan and a blade two facets.
fn cost(p: &Plant) -> usize {
    match (p.form, p.rich) {
        (3, _) => 60,
        (1, rich) => {
            let (lobes, sides, sprigs) = mat_detail(rich, p.roll);
            lobes * (sides * if rich { 3 } else { 1 } + sprigs)
        }
        (_, rich) => blade_count(rich) * if rich { 3 } else { 2 } + 2,
    }
}

/// The most triangles the whole heath may be drawn with.
const BUDGET: usize = 4_500_000;

/// Add one plant's triangles to the batches of its tile, by part.
fn plant(parts: &mut [Geometry; 4], plant: Plant) {
    let Plant {
        p,
        form,
        roll,
        scale,
        rich,
    } = plant;
    let rgb = |hex| crate::scene::color(hex).to_linear().to_f32_array();
    if form == 3 {
        // One boulder with a couple of its own chips lying against it.
        let stone = &mut parts[Part::Stone as usize];
        let r = 0.34 + 0.5 * scale * fleck(roll, 1);
        let squat = 0.5 + 0.35 * fleck(roll, 2);
        boulder(stone, p, Vec3::new(r, r * squat, r * (0.7 + 0.3 * fleck(roll, 3))), roll);
        for k in 0..2 {
            let a = roll * 3. + k as f32 * 2.2;
            let small = r * (0.22 + 0.2 * fleck(roll, 5 + k));
            let off = Vec3::new(a.cos(), 0., a.sin()) * (r * 0.95 + small);
            boulder(stone, p + off, Vec3::new(small, small * 0.7, small), roll + 1.7 + k as f32);
        }
        return;
    }
    if form == 1 {
        // A crowberry mat: a few low cushions grown into one another,
        // none of them higher than a boot.
        let shrub = &mut parts[Part::Shrub as usize];
        let (lobes, sides, sprigs) = mat_detail(rich, roll);
        for k in 0..lobes {
            let a = roll + 2.39996 * k as f32;
            let out = (k as f32 / lobes as f32).sqrt() * 0.8 * scale;
            let at = p + Vec3::new(a.cos() * out * 1.25, 0.06, a.sin() * out);
            let r = scale * (0.6 - 0.05 * k as f32) * (0.8 + 0.4 * fleck(roll, 10 + k));
            let height = (r * (0.15 + 0.12 * fleck(roll, 20 + k))).min(0.26);
            // Mostly the day's heath colour; some cushions keep their
            // green and some have gone to wine.
            let v = 0.8 + 0.3 * fleck(roll, 30 + k);
            let tint = match fleck(roll, 35 + k) {
                h if h < 0.5 => [0.84 * v, 1.03 * v, 0.8 * v],
                h if h > 0.86 => [1.08 * v, 0.9 * v, 0.92 * v],
                _ => [v; 3],
            };
            cushion(shrub, at, Vec2::new(r, r * 0.82), height, a, tint, sides, sprigs);
        }
        return;
    }
    // A tussock: narrow blades standing in the middle and falling outward,
    // all of them leaning the way the wind has left them.
    let blades = blade_count(rich);
    for j in 0..blades {
        let a = roll + 2.39996 * j as f32;
        let ring = j as f32 / blades as f32;
        let axis = Vec3::new(a.cos(), 0., a.sin());
        let cross = Vec3::new(-axis.z, 0., axis.x);
        let root = p + axis * (0.03 + ring * 0.13) * scale;
        let length = (0.5 + 0.34 * fleck(roll, j) - 0.14 * ring) * scale;
        let splay = 0.16 + 0.5 * ring;
        let comb = DOWNWIND * length * 0.2;
        let mid = root + (Vec3::Y * 0.56 + axis * splay * 0.42) * length + comb * 0.4;
        let tip = root + (Vec3::Y * (0.98 - 0.42 * ring) + axis * splay) * length + comb;
        let w = cross * (0.034 + 0.016 * fleck(roll, 50 + j)) * scale * if rich { 1. } else { 2.2 };
        let shade = 0.82 + 0.26 * fleck(roll, 70 + j);
        let (low, high) = (grey(0.52 * shade), grey(shade));
        let blade = &mut parts[Part::Blade as usize];
        if rich {
            blade.tri(root - w, root + w, mid + w * 0.7, [low, low, high]);
            blade.tri(root - w, mid + w * 0.7, mid - w * 0.7, [low, high, high]);
        } else {
            blade.tri(root - w, root + w, mid, [low, low, high]);
        }
        blade.tri(mid - w * 0.7, mid + w * 0.7, tip, [high, high, grey(shade * 1.12)]);
        if form == 2 && j % 4 == 1 {
            // Small, softly lobed petals: a seasonal fleck above the
            // blades, never a year-round pink triangle on the heath.
            let side = cross * 0.07 * scale;
            let centre = tip + Vec3::Y * 0.02 * scale;
            let outer = tip + Vec3::Y * 0.15 * scale + axis * 0.02 * scale;
            let petal = rgb([0xd9c79b, 0xd3acc5, 0x7d6cc4, 0xe0b53a][(roll * 7.3) as usize % 4]);
            let petals = &mut parts[Part::Petal as usize];
            petals.tri(centre - side, centre + side, outer, [petal; 3]);
            petals.tri(centre + side, centre - side, centre + Vec3::Y * 0.09 * scale, [petal; 3]);
        }
    }
}

/// One mat of heath as a mesh of its own, about three metres across and
/// ankle high, for a place that grows its own (a berry patch). Its vertex
/// colour is light and shade; the material gives the leaf colour.
pub fn bush(roll: f32) -> Mesh {
    let mut parts: [Geometry; 4] = Default::default();
    plant(&mut parts, Plant { p: Vec3::ZERO, form: 1, roll, scale: 1.3, rich: true });
    let [shrub, ..] = parts;
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, shrub.p)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, shrub.n)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, shrub.c)
}

/// One basalt boulder a metre through, centred on the origin, for things
/// built of stone (a cairn, a dry-stone windbreak). Its vertex colour is
/// light and shade; the material gives the stone its colour.
pub fn stone(roll: f32) -> Mesh {
    let mut g = Geometry::default();
    boulder(&mut g, Vec3::new(0., -0.21, 0.), Vec3::splat(0.5), roll);
    for (k, c) in g.c.chunks_mut(3).enumerate() {
        let v = 0.8 + 0.34 * g.n[k * 3][1] - 0.1 * fleck(roll, 90 + k);
        c.fill([v, v, v, 1.]);
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, g.p)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, g.n)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, g.c)
}

/// The heath's two living materials, recoloured as the year turns.
#[derive(Resource)]
pub struct Seasonal {
    pub shrub: Handle<StandardMaterial>,
    pub blade: Handle<StandardMaterial>,
}

/// Marks the petal batches, shown only while the flowers are out.
#[derive(Component)]
pub struct Petals;

/// Share the rendered ground triangles for rooting, without altering relief or
/// road generation. World-space batches avoid an entity per tuft.
pub(super) fn build(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    feed: &crate::Feed,
    dims: (usize, usize),
    pos: &[[f32; 3]],
    green: &[f32],
    land: &[bool],
) {
    if std::env::args().any(|a| a == "--no-flora") {
        return;
    }
    let threshold = 6.;
    let mut segments = Vec::new();
    for route in &feed.network.routes {
        segments.extend(route.points.windows(2).map(|pair| {
            [
                Vec2::new(pair[0][0] as f32, pair[0][1] as f32),
                Vec2::new(pair[1][0] as f32, pair[1][1] as f32),
            ]
        }));
    }
    let clear = |p: Vec2| {
        feed.ground.kernel.gap(p.x as f64, p.y as f64) > 16.
            && segments.iter().all(|&[a, b]| {
                let low = a.min(b) - Vec2::splat(threshold);
                let high = a.max(b) + Vec2::splat(threshold);
                if p.x < low.x || p.x > high.x || p.y < low.y || p.y > high.y {
                    return true;
                }
                let v = b - a;
                let t = ((p - a).dot(v) / v.length_squared().max(0.001)).clamp(0., 1.);
                p.distance_squared(a + t * v) > threshold * threshold
            })
    };
    let mut plants = scatter(feed.seed, dims.0, dims.1, pos, green, land, clear);
    let regional = plants.len();
    // The 40 m regional lattice deliberately skips town foundations.
    // Fill this gap with stands of low coastal heath and exposed basalt.
    // One stable lattice per island keeps adjacent house plots continuous.
    let d = &feed.data;
    let rooms: Vec<_> = d
        .rooms
        .iter()
        .enumerate()
        .filter(|(_, r)| r.z == 0.)
        .map(|(i, r)| {
            (
                crate::scene::center(r).xz(),
                crate::scene::facing(d, i).inverse(),
                Vec2::new(r.width as f32, r.depth as f32) * 0.5,
            )
        })
        .collect();
    let mut lanes = Vec::new();
    for s in d.streets() {
        lanes.push((
            Vec2::new(s.a[0] as f32, s.a[1] as f32),
            Vec2::new(s.b[0] as f32, s.b[1] as f32),
            if s.road { 5.5 } else { 3.5 },
        ));
    }
    lanes.extend(segments.iter().map(|&[a, b]| (a, b, 5.5)));
    let mut seen = std::collections::BTreeSet::new();
    for (j, r) in d
        .rooms
        .iter()
        .enumerate()
        .filter(|(_, r)| r.z == 0. && !r.outdoor && r.building != "outside")
    {
        let home = crate::scene::center(&d.rooms[j]).xz();
        let radius = 49. + (r.width.max(r.depth) as f32 * 0.5).min(30.);
        let nearby: Vec<_> = rooms
            .iter()
            .filter(|(c, _, half)| c.distance(home) < radius + half.length() + 6.)
            .collect();
        let roads: Vec<_> = lanes
            .iter()
            .filter(|(a, b, _)| {
                (a.min(*b) - 6.).cmple(home + radius).all()
                    && (a.max(*b) + 6.).cmpge(home - radius).all()
            })
            .collect();
        let step = 4.5;
        let start = ((home - radius) / step).floor().as_ivec2();
        let end = ((home + radius) / step).ceil().as_ivec2();
        for x in start.x..=end.x {
            for z in start.y..=end.y {
                let noise = |salt| roll(feed.seed, x as usize, z as usize, salt);
                let point = Vec2::new(x as f32 + noise(901), z as f32 + noise(902)) * step;
                if point.distance(home) > radius || !seen.insert((x, z)) {
                    continue;
                }
                // Heath grows in drifts with open grass between, not as
                // one mat every few paces: thick where the stand is
                // strong, a lone tussock or a stone where it is not.
                let stand = stand(feed.seed, point);
                let drift = stand > 0.56;
                let chance = if drift {
                    0.92
                } else if stand > 0.4 {
                    0.3
                } else {
                    0.1
                };
                if noise(903) > chance {
                    continue;
                }
                if nearby.iter().any(|&&(c, inv, half)| {
                    let offset = point - c;
                    let local = inv * Vec3::new(offset.x, 0., offset.y);
                    local.xz().abs().cmple(half + 3.8).all()
                }) || roads.iter().any(|&&(a, b, gap)| {
                    let delta = b - a;
                    let t =
                        ((point - a).dot(delta) / delta.length_squared().max(0.001)).clamp(0., 1.);
                    point.distance(a + delta * t) < gap
                }) {
                    continue;
                }
                let (px, pz) = (point.x as f64, point.y as f64);
                if feed.ground.kernel.gap(px, pz) > 30. {
                    continue;
                }
                let y = super::surface(&feed.ground, px, pz) as f32;
                if y < 0. {
                    continue;
                }
                let rock = noise(904) < if drift { 0.08 } else { 0.3 };
                let turn = noise(905) * std::f32::consts::TAU;
                // A stone with grass grown up against it, a mat of heath
                // with tussocks standing round its edge, or the tussocks
                // alone out on the grass.
                let grown = 1. + (stand - 0.56).clamp(0., 0.18) * 2.;
                for k in 0..if drift { 5 } else { 3 } {
                    let a = turn + k as f32 * 2.4;
                    let reach = if drift { grown } else { 1. };
                    let offset = Vec3::new(a.cos(), 0., a.sin()) * (k as f32 * 0.5 + 0.3).min(1.5) * reach;
                    let scale = (0.85 + noise(910 + k) * 0.95) * (1. - 0.12 * k as f32);
                    let form = match (rock, k) {
                        (true, 0) => 3,
                        (false, 0 | 1) if drift => 1,
                        (_, 2 | 4) if noise(915) < 0.3 => 2,
                        _ => 0,
                    };
                    let scale = if form == 1 { scale * grown } else { scale };
                    let (px, pz) = ((point.x + offset.x) as f64, (point.y + offset.z) as f64);
                    let y = if k == 0 { y } else { super::surface(&feed.ground, px, pz) as f32 };
                    plants.push(Plant {
                        p: Vec3::new(point.x, y - if form == 3 { 0.14 } else { 0.05 }, point.y) + offset,
                        form,
                        roll: a,
                        scale,
                        rich: true,
                    });
                }
            }
        }
    }
    // The open tundra beyond the two first towns' own ground: stands of
    // heath a few hundred metres out, each with its tussocks and now and
    // then a boulder, where the regional lattice alone would leave a lawn.
    for town in d.settlements.iter().filter(|t| crate::scene::hand_placed(&t.key)) {
        let x0 = town.origin_x as f32;
        for k in 0..390usize {
            let at = Vec2::new(x0 + 15. + (k * 281 % 961) as f32, (k * k * 7 % 983) as f32 - 85.);
            let y = super::surface(&feed.ground, at.x as f64, at.y as f64) as f32;
            if y < 2.
                || rooms.iter().any(|(c, _, _)| at.distance(*c) < 32.)
                || lanes.iter().any(|&(a, b, _)| {
                    let v = b - a;
                    at.distance(a + v * ((at - a).dot(v) / v.length_squared().max(1.)).clamp(0., 1.)) < 6.
                })
            {
                continue;
            }
            let turn = k as f32 * 1.7;
            let size = 1.05 + (k % 7) as f32 * 0.09;
            for j in 0..7usize {
                let a = turn + j as f32 * 2.4;
                let offset = Vec2::new(a.cos(), a.sin()) * (j as f32 * 0.55);
                let form = match j {
                    0..=2 => 1,
                    6 if k % 4 == 0 => 3,
                    _ => 0,
                };
                let p = at + offset * if form == 3 { 1.4 } else { 1. };
                let y = super::surface(&feed.ground, p.x as f64, p.y as f64) as f32;
                plants.push(Plant {
                    p: Vec3::new(p.x, y - if form == 3 { 0.14 } else { 0.05 }, p.y),
                    form,
                    roll: a,
                    scale: size * if form == 3 { 1.5 } else { 1. - 0.08 * j as f32 },
                    rich: true,
                });
            }
        }
    }
    // A sparse, seeded share of the placements also gets a Kenney model
    // (bushes, grass, flowers); the heath batches below stay as the
    // ground cover and as what is left if a model fails to load.
    let mut models = Vec::new();
    for p in &plants {
        let r = p.roll / std::f32::consts::TAU;
        if p.form < 3 && r < 0.035 && models.len() < 2500 {
            models.push((p.p, p.form, (r * 1.0e5) as usize, p.scale));
        }
    }
    commands.insert_resource(crate::kenney::Scatter(models));
    // Spend what the settlements leave of the budget on the open country,
    // and thin the settlements themselves only if they alone overrun it.
    // Seed 42 has 235,000 plants in the open country and 32,000 round its
    // settlements: about two million triangles each, drawn this way.
    let open: usize = plants[..regional].iter().map(cost).sum();
    let towns: usize = plants[regional..].iter().map(cost).sum();
    if open + towns > BUDGET {
        let keep = BUDGET.saturating_sub(open) as f32 / towns as f32;
        for p in &mut plants[regional..] {
            p.rich = fleck(p.roll, 99) < keep;
        }
    }
    let mut tiles: std::collections::BTreeMap<(i32, i32), [Geometry; 4]> = Default::default();
    for p in plants {
        let key = (
            ((p.p.x as f64 - X0) / 1400.) as i32,
            ((p.p.z as f64 - Y0) / 1400.) as i32,
        );
        plant(tiles.entry(key).or_default(), p);
    }
    let mut material = || {
        materials.add(StandardMaterial {
            cull_mode: None,
            perceptual_roughness: 0.96,
            ..default()
        })
    };
    let mats = [material(), material(), material(), material()];
    for parts in tiles.into_values() {
        for (part, batch) in parts.into_iter().enumerate() {
            if batch.p.is_empty() {
                continue;
            }
            let mesh = Mesh::new(
                PrimitiveTopology::TriangleList,
                RenderAssetUsages::RENDER_WORLD,
            )
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, batch.p)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, batch.n)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, batch.c);
            let mut e = commands.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(mats[part].clone()),
                Transform::default(),
                NotShadowCaster,
                crate::snow::Sinks,
            ));
            if part == Part::Petal as usize {
                e.insert((Petals, Visibility::Hidden));
            }
        }
    }
    let [shrub, blade, _, _] = mats;
    commands.insert_resource(Seasonal { shrub, blade });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn(form: usize, rich: bool) -> [Geometry; 4] {
        let mut parts: [Geometry; 4] = Default::default();
        for k in 0..40 {
            let (roll, scale) = (k as f32 * 0.37, 0.6 + k as f32 * 0.035);
            plant(&mut parts, Plant { p: Vec3::ZERO, form, roll, scale, rich });
        }
        parts
    }

    /// Heath lies lower than a boot, grass stands to the knee or the hip, a
    /// boulder is something to sit on: nothing on the moor is a three-metre
    /// cone any more.
    #[test]
    fn the_heath_is_low_the_grass_knee_high_and_a_stone_a_seat() {
        for rich in [true, false] {
            for (form, part, low, high) in [
                (1, Part::Shrub, 0.08, 0.75),
                (0, Part::Blade, 0.25, 1.9),
                (3, Part::Stone, 0.2, 1.6),
            ] {
                let parts = drawn(form, rich);
                let g = &parts[part as usize];
                assert!(!g.p.is_empty() && g.p.len() == g.n.len() && g.p.len() == g.c.len());
                let top = g.p.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
                assert!((low..high).contains(&top), "form {form} stands {top} m");
                for (p, n) in g.p.iter().zip(&g.n) {
                    assert!(p.iter().chain(n).all(|v| v.is_finite()));
                    let length = Vec3::from(*n).length();
                    assert!((0.98..1.02).contains(&length), "form {form} normal {length}");
                }
                for other in [Part::Shrub, Part::Blade, Part::Stone] {
                    assert!(other == part || parts[other as usize].p.is_empty());
                }
            }
        }
    }

    /// What a plant is charged against the budget is what it is drawn with.
    #[test]
    fn a_plant_costs_the_triangles_it_draws() {
        for rich in [true, false] {
            for form in [0, 1, 3] {
                for k in 0..12 {
                    let p = Plant { p: Vec3::ZERO, form, roll: k as f32 * 0.9, scale: 1.2, rich };
                    let mut parts: [Geometry; 4] = Default::default();
                    plant(&mut parts, p);
                    let tris: usize = parts.iter().map(|g| g.p.len() / 3).sum();
                    assert!(tris <= cost(&p), "form {form} rich {rich}: {tris} > {}", cost(&p));
                }
            }
        }
    }

    /// Stands of heath have soft edges: the field never jumps between
    /// neighbouring paces, and it is not the same everywhere.
    #[test]
    fn heath_stands_in_drifts() {
        let mut thick = 0;
        for k in 0..400 {
            let at = Vec2::new(k as f32 * 7.3, k as f32 * 3.1 - 500.);
            let (a, b) = (stand(42, at), stand(42, at + Vec2::X));
            assert!((a - b).abs() < 0.12, "{a} beside {b}");
            thick += usize::from(a > 0.56);
        }
        assert!((60..260).contains(&thick), "{thick} of 400 paces in heath");
    }
}
