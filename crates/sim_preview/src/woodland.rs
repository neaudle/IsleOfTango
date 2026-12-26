//! Seeded, render-only woodland: small Sitka spruce groves in sheltered
//! valleys and planted beside the settlements, with alder and willow thickets
//! along the wet ground and at the edge of the spruce. Exposed moor, ridges
//! and shore stay open tundra. The spruce keep their needles; the thickets
//! bud, turn and drop their leaves with the day of the year. Nothing here is
//! inventory or a path obstacle.
use super::{CELL, X0, Y0, fbm, smooth, vnoise};
use bevy::{asset::RenderAssetUsages, mesh::PrimitiveTopology, prelude::*};
use rayon::prelude::*;

/// The most trees the island grows; a denser placement is thinned evenly.
const MOST: usize = 60_000;
/// Metres across one batch of trees, so the camera culls what it cannot see.
const TILE: f64 = 700.;
/// Heights in metres the spruce and thicket models are built at; a tree
/// uses the nearer one, scaled to its own height.
const SPRUCE_MODELS: [f32; 2] = [7., 12.];
const THICKET_MODELS: [f32; 2] = [3.8, 5.4];
/// Exposure (0 sheltered to 1 open) each wind-shaped spruce model is built at.
const BLOWN: [f32; 3] = [0.1, 0.5, 0.9];
/// Differently grown models of each kind, size and exposure.
const VARIANTS: usize = 4;
/// The way the prevailing wind pushes a crown (x, z), from the south-west.
const LEE: Vec2 = Vec2::new(0.8, -0.6);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Spruce,
    Alder,
    Willow,
}

#[derive(Clone, Copy, Debug)]
struct Tree {
    p: Vec3,
    kind: Kind,
    height: f32,
    turn: f32,
    vary: f32,
    /// 0 in a hollow to 1 in the open: how far the wind has shaped the crown.
    blown: f32,
    /// Rise of the ground per metre east and south, for what lies on it.
    grade: Vec2,
}

fn roll(seed: u64, x: i64, z: i64, salt: u64) -> f32 {
    let mut v = seed
        ^ (x as u64).wrapping_mul(0x9e3779b97f4a7c15)
        ^ (z as u64).wrapping_mul(0xd1b54a32d192ed03)
        ^ salt.wrapping_mul(0x2545f4914f6cdd1d);
    v = (v ^ (v >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    v = (v ^ (v >> 27)).wrapping_mul(0x94d049bb133111eb);
    ((v ^ (v >> 31)) >> 40) as f32 / 16_777_216.
}

/// Metres the land around each lattice point stands above it, averaged over
/// rings 120 m and 280 m out: positive in a valley or hollow, negative on a
/// ridge or headland. The sea counts as level ground, so a shore is exposed.
pub fn shelter(heights: &[f64], nx: usize, ny: usize) -> Vec<f32> {
    const RING: [(isize, isize); 8] = [
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
        (0, -1),
        (1, -1),
    ];
    (0..ny)
        .into_par_iter()
        .flat_map_iter(|j| {
            (0..nx).map(move |i| {
                let at = |di: isize, dj: isize| {
                    let a = (i as isize + di).clamp(0, nx as isize - 1) as usize;
                    let b = (j as isize + dj).clamp(0, ny as isize - 1) as usize;
                    heights[b * nx + a].max(0.)
                };
                let here = at(0, 0);
                let ring = |r: isize| {
                    RING.iter().map(|&(a, b)| at(a * r, b * r)).sum::<f64>() / 8. - here
                };
                (0.5 * ring(3) + 0.5 * ring(7)) as f32
            })
        })
        .collect()
}

/// How thickly spruce and thicket grow at one spot, each 0 (none) to 1, from
/// `shelter` in metres, `h` metres above the sea, `wet` 0 to 1, `gap` metres
/// from levelled settlement ground and two broad noises 0 to 1. Pure.
pub fn stand(shelter: f64, h: f64, wet: f64, gap: f64, broad: f64, patch: f64) -> (f64, f64) {
    if h < 5. || gap < 40. {
        return (0., 0.);
    }
    // Planted shelter stands: in a ring of ground beside every settlement
    // people grew trees on land that would not seed them unaided.
    let ring = smooth(40., 70., gap) * (1. - smooth(190., 340., gap));
    let planted = ring * smooth(0.53, 0.61, patch);
    let edge = ring * smooth(0.47, 0.53, patch) * (1. - smooth(0.55, 0.61, patch));
    // Wild groves: only the deepest valleys and hollows, in broad stands.
    let score = shelter + (broad - 0.5) * 14.;
    let wild = smooth(15.5, 20., score);
    let fringe = smooth(11.5, 14.5, score) * (1. - smooth(16., 20., score));
    let low = 1. - smooth(150., 260., h);
    let dry = 1. - smooth(0.8, 0.95, wet);
    let spruce = wild.max(planted) * low * dry;
    let bank = smooth(0.5, 0.75, wet) * smooth(2., 9., shelter) * smooth(0.38, 0.6, patch);
    let thicket = (0.7 * fringe.max(edge)).max(bank)
        * (1. - 0.75 * spruce)
        * (1. - smooth(190., 300., h));
    (spruce, thicket)
}

/// Line segments with a clearance, hashed by 80 m cell.
#[derive(Default)]
struct Lines(std::collections::HashMap<(i32, i32), Vec<(Vec2, Vec2, f32)>>);

impl Lines {
    const CELL: f32 = 80.;
    fn add(&mut self, a: Vec2, b: Vec2, clear: f32) {
        let low = ((a.min(b) - clear) / Self::CELL).floor().as_ivec2();
        let high = ((a.max(b) + clear) / Self::CELL).floor().as_ivec2();
        for x in low.x..=high.x {
            for z in low.y..=high.y {
                self.0.entry((x, z)).or_default().push((a, b, clear));
            }
        }
    }
    fn clear(&self, p: Vec2) -> bool {
        let key = (p / Self::CELL).floor().as_ivec2();
        self.0.get(&(key.x, key.y)).is_none_or(|v| {
            v.iter().all(|&(a, b, clear)| {
                let d = b - a;
                let t = ((p - a).dot(d) / d.length_squared().max(0.001)).clamp(0., 1.);
                p.distance_squared(a + d * t) > clear * clear
            })
        })
    }
}

/// What the placement reads of the island besides the lattice.
pub struct Site<'a> {
    pub seed: u64,
    pub dims: (usize, usize),
    pub pos: &'a [[f32; 3]],
    pub gaps: &'a [f64],
    pub green: &'a [f32],
}

fn place(
    site: &Site,
    shelter: &[f32],
    wet: impl Fn(f64, f64) -> f64 + Sync,
    keep: impl Fn(Vec2) -> bool + Sync,
    root: impl Fn(f64, f64, [f32; 4], f32, f32) -> Option<f32> + Sync,
) -> Vec<Tree> {
    let (nx, ny) = site.dims;
    let seed = site.seed;
    let level = crate::water::LEVEL;
    let mut trees: Vec<Tree> = (0..ny - 1)
        .into_par_iter()
        .flat_map_iter(|j| {
            let mut row = Vec::new();
            for i in 0..nx - 1 {
                let a = j * nx + i;
                let c = [a, a + 1, a + nx, a + nx + 1];
                let y = c.map(|k| site.pos[k][1]);
                let top = y.into_iter().fold(f32::NEG_INFINITY, f32::max);
                let low = y.into_iter().fold(f32::INFINITY, f32::min);
                if top - low > CELL as f32 * 0.55 || top < level + 4. {
                    continue;
                }
                let lee = c.iter().map(|&k| shelter[k]).sum::<f32>() / 4.;
                let gap = c.iter().map(|&k| site.gaps[k]).fold(f64::INFINITY, f64::min);
                if gap < 40. || (lee < 1. && gap > 400.) {
                    continue;
                }
                let (x0, z0) = (f64::from(site.pos[a][0]), f64::from(site.pos[a][2]));
                let (cx, cz) = (x0 + CELL * 0.5, z0 + CELL * 0.5);
                let broad = fbm(cx / 520. + 13., cz / 520. - 7., 3);
                let patch = fbm(cx / 150. - 31., cz / 150. + 5., 2);
                let h = f64::from((top + low) * 0.5 - level);
                let (spruce, thicket) =
                    stand(f64::from(lee), h, wet(cx, cz), gap, broad, patch);
                if spruce <= 0. && thicket <= 0. {
                    continue;
                }
                let blown = (1. - smooth(-2., 9., f64::from(lee))) as f32;
                let (ci, cj) = (i as i64, j as i64);
                for k in 0..17u64 {
                    let salt = 300 + k * 7;
                    let is_spruce = k < 13;
                    let density = if is_spruce { spruce * 0.9 } else { thicket * 0.8 };
                    if f64::from(roll(seed, ci, cj, salt)) >= density {
                        continue;
                    }
                    let (u, v) = (roll(seed, ci, cj, salt + 1), roll(seed, ci, cj, salt + 2));
                    let (x, z) = (x0 + f64::from(u) * CELL, z0 + f64::from(v) * CELL);
                    let at = Vec2::new(x as f32, z as f32);
                    // Keep each tree's own patch of ground: nothing roots
                    // where the turf already gives way to rock or shingle.
                    let turf = site.green[c[(k % 4) as usize]];
                    if turf < 0.5 || !keep(at) {
                        continue;
                    }
                    let Some(ground) = root(x, z, y, u, v) else {
                        continue;
                    };
                    let size = roll(seed, ci, cj, salt + 3);
                    let fine = vnoise(x / 23., z / 23.) as f32;
                    let (kind, height) = if is_spruce {
                        // Old trees stand in the heart of a grove; the edge
                        // and the wind keep the rest short.
                        let core = spruce as f32;
                        (
                            Kind::Spruce,
                            (4.2 + 6.5 * core * (0.45 + 0.55 * size) + 3. * size * size)
                                * (1. - 0.3 * blown),
                        )
                    } else if fine + (wet(x, z) as f32 - 0.4) * 0.5 > 0.55 {
                        (Kind::Willow, 2.4 + 2.4 * size)
                    } else {
                        (Kind::Alder, 3.2 + 3.6 * size)
                    };
                    row.push(Tree {
                        p: Vec3::new(at.x, ground, at.y),
                        kind,
                        height,
                        turn: roll(seed, ci, cj, salt + 4) * std::f32::consts::TAU,
                        vary: roll(seed, ci, cj, salt + 5),
                        blown,
                        grade: Vec2::new(
                            (y[1] - y[0] + y[3] - y[2]) / (2. * CELL as f32),
                            (y[2] - y[0] + y[3] - y[1]) / (2. * CELL as f32),
                        ),
                    });
                }
            }
            row
        })
        .collect();
    #[cfg(test)]
    eprintln!("woodland before thinning: {}", trees.len());
    if trees.len() > MOST {
        let share = MOST as f32 / trees.len() as f32;
        trees.retain(|t| roll(seed, t.p.x as i64, t.p.z as i64, 977) < share);
    }
    trees
}

/// Leaf colour of a thicket on `day` of the year and whether a `late` one is
/// in leaf: late thickets bud a fortnight after the early ones and drop a
/// fortnight before, so a stand thins rather than vanishes.
/// `None` while the branches are bare. Spruce is always in leaf.
pub fn leaf(kind: Kind, late: bool, day: u32) -> Option<LinearRgba> {
    let keys: &[(u32, u32)] = match kind {
        Kind::Spruce => return Some(LinearRgba::WHITE),
        // Alder: bright bud, deep summer green, then a dull russet.
        Kind::Alder => &[
            (104, 0xa4b95a),
            (150, 0x4b6438),
            (242, 0x4d6236),
            (276, 0x8f7c33),
            (300, 0xa2622c),
            (318, 0x80522c),
        ],
        // Willow: silver-green all summer, clear yellow in autumn.
        Kind::Willow => &[
            (94, 0xbccb6c),
            (150, 0x7d9760),
            (238, 0x80985c),
            (268, 0xc9b23c),
            (294, 0xd89d2c),
            (310, 0xa9742e),
        ],
    };
    let d = day % 365;
    let (first, last) = (keys[0].0, keys[keys.len() - 1].0);
    let (open, shut) = if late { (first + 13, last - 15) } else { (first, last) };
    if d < open || d >= shut {
        return None;
    }
    let w = keys.windows(2).find(|w| d < w[1].0).unwrap_or(&keys[keys.len() - 2..]);
    let t = (d.max(w[0].0) - w[0].0) as f32 / (w[1].0 - w[0].0) as f32;
    let (a, b) = (
        crate::scene::color(w[0].1).to_linear(),
        crate::scene::color(w[1].1).to_linear(),
    );
    Some(a.mix(&b, t.clamp(0., 1.)))
}

#[derive(Default)]
struct Geometry {
    p: Vec<[f32; 3]>,
    c: Vec<[f32; 4]>,
}

impl Geometry {
    fn tri(&mut self, p: [Vec3; 3], c: [[f32; 3]; 3]) {
        self.p.extend(p.map(|v| v.to_array()));
        self.c.extend(c.map(|[r, g, b]| [r, g, b, 1.]));
    }
    fn mesh(self) -> Mesh {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.p)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.c);
        mesh.compute_flat_normals();
        mesh
    }
}

fn hex(c: u32) -> [f32; 3] {
    let c = crate::scene::color(c).to_linear();
    [c.red, c.green, c.blue]
}

fn blend(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
}

/// A tapering stem from `a` to `b`, three-sided.
fn stem(g: &mut Geometry, a: Vec3, b: Vec3, ra: f32, rb: f32, turn: f32, c: [f32; 3]) {
    let dark = c.map(|v| v * 0.62);
    for k in 0..3 {
        let side = |n: usize| {
            let t = turn + std::f32::consts::TAU * n as f32 / 3.;
            Vec3::new(t.cos(), 0., t.sin())
        };
        let (u, v) = (side(k), side(k + 1));
        let shade = if k == 0 { c } else { blend(c, dark, k as f32 * 0.5) };
        g.tri([a + u * ra, b + u * rb, a + v * ra], [dark, shade, dark]);
        g.tri([a + v * ra, b + u * rb, b + v * rb], [dark, shade, shade]);
    }
}

/// The ground under a crown: a ragged patch of dark litter lying on the
/// slope, so a tree stands in its own shade and a grove reads as one mass.
fn litter(g: &mut Geometry, t: &Tree, radius: f32, c: [f32; 3]) {
    let lie = |v: Vec3| v + Vec3::Y * (0.14 + v.x * t.grade.x + v.z * t.grade.y);
    let n = 7;
    let rim = |j: usize| {
        let a = t.turn + std::f32::consts::TAU * j as f32 / n as f32;
        let r = radius * (0.78 + 0.3 * ((a * 2.6 + t.vary * 8.).sin() * 0.5 + 0.5));
        t.p + lie(Vec3::new(a.cos() * r, 0., a.sin() * r))
    };
    let edge = blend(c, hex(0x5e5a3c), 0.6);
    for j in 0..n {
        g.tri([rim(j), t.p + Vec3::Y * 0.14, rim((j + 1) % n)], [edge, c, edge]);
    }
}

/// How far a spruce's lowest boughs reach from its trunk, in metres.
fn reach(t: &Tree) -> f32 {
    t.height * (0.25 + 0.05 * (1. - t.blown)) + 0.7
}

/// A Sitka spruce: a grey trunk carrying whorls of drooping boughs that
/// shorten to a leader. Each bough is a folded blade, dark at the trunk and
/// lighter at its tip, longer to leeward the more exposed the tree is.
fn spruce(g: &mut Geometry, t: &Tree) {
    let h = t.height;
    let lee = Vec3::new(LEE.x, 0., LEE.y);
    let lean = lee * h * 0.035 * t.blown;
    let bark = blend(hex(0x4f463d), hex(0x6a6459), t.vary);
    let axis = |f: f32| t.p + lean * f * f + Vec3::Y * h * f;
    stem(g, t.p - Vec3::Y * 0.5, axis(0.8), h * 0.028 + 0.06, h * 0.01, t.turn, bark);
    // Blue-grey needles on some trees, yellower on others.
    let deep = blend(hex(0x18241f), hex(0x1e2a1c), t.vary);
    let tip = blend(hex(0x31463c), hex(0x3d4d31), t.vary);
    let reach = reach(t);
    let tiers = if h > 9. { 6 } else { 5 };
    for k in 0..tiers {
        let f = k as f32 / tiers as f32;
        let centre = axis(0.1 + 0.74 * f);
        let radius = reach * (1. - f).powf(0.85) + 0.25;
        let boughs = if k + 2 >= tiers { 4 } else { 5 };
        // Upper whorls catch more light.
        let lit = blend(tip, hex(0x566b4d), 0.25 + 0.45 * f);
        let inner = blend(deep, tip, 0.1 + 0.25 * f);
        for j in 0..boughs {
            let a = t.turn
                + k as f32 * 2.1
                + std::f32::consts::TAU * j as f32 / boughs as f32
                + 0.35 * (t.vary * 31. + (k * 5 + j) as f32 * 1.9).sin();
            let dir = Vec3::new(a.cos(), 0., a.sin());
            let across = Vec3::new(-dir.z, 0., dir.x);
            let own = 0.82 + 0.3 * ((a * 3.3 + t.vary * 17.).sin() * 0.5 + 0.5);
            let r = radius * own * (1. + 0.5 * t.blown * dir.dot(lee)).max(0.4);
            let root = centre + Vec3::Y * (0.085 * h + 0.1);
            let end = centre + dir * r - Vec3::Y * (0.3 * r + 0.035 * h * (1. - f));
            let shoulder = centre + dir * r * 0.5 - Vec3::Y * (0.24 * r + 0.02 * h);
            let (left, right) = (shoulder - across * r * 0.4, shoulder + across * r * 0.4);
            g.tri([root, left, end], [inner, tip, lit]);
            g.tri([root, end, right], [inner, lit, deep]);
        }
    }
    // The leader: a thin spire above the last whorl.
    let (base, top) = (axis(0.84), axis(1.));
    for j in 0..3 {
        let side = |n: usize| {
            let a = t.turn + std::f32::consts::TAU * n as f32 / 3.;
            base + Vec3::new(a.cos(), 0., a.sin()) * (0.035 * h + 0.12)
        };
        g.tri([side(j), top, side(j + 1)], [tip, blend(tip, hex(0x566b4d), 0.7), deep]);
    }
}

/// An alder or willow thicket: a clump of rounded leaf masses that reach
/// almost to the ground (into `leaves`), each on a leaning grey
/// stem with a spray of twigs that stays all year (into `wood`). The leaves'
/// vertex colour is only light and shade; the material gives the day's hue.
fn thicket(wood: &mut Geometry, leaves: &mut Geometry, t: &Tree) {
    let h = t.height;
    let willow = t.kind == Kind::Willow;
    let bark = if willow {
        blend(hex(0x6f6650), hex(0x8a7a52), t.vary)
    } else {
        blend(hex(0x5c5750), hex(0x77736b), t.vary)
    };
    let pale = bark.map(|v| v * 1.25);
    // Willow shoots are gold in winter; alder brush is a dull purple-brown.
    let twig = if willow { hex(0xb08a45) } else { hex(0x6b5650) };
    let lee = Vec3::new(LEE.x, 0., LEE.y) * (0.06 + 0.2 * t.blown);
    // Willow spreads low and wide; alder stands taller and closer.
    let (wide, tall) = if willow { (1.35, 0.8) } else { (1., 1.) };
    let lobes = if h > 4.4 { 5 } else { 4 };
    for k in 0..lobes {
        let a = t.turn + std::f32::consts::TAU * k as f32 / (lobes - 1) as f32 + t.vary;
        let out = Vec3::new(a.cos(), 0., a.sin());
        let across = Vec3::new(-out.z, 0., out.x);
        let own = 0.8 + 0.4 * ((t.vary * 13. + k as f32 * 2.3).sin() * 0.5 + 0.5);
        // The first mass is the crown of the clump; the rest lean out round it.
        let (reach, lift, rx, ry) = if k == 0 {
            (0.05, 0.62 * tall, 0.33 * wide, 0.36 * tall)
        } else {
            (0.34 * wide * own, 0.4 * tall * own, 0.3 * wide * own, 0.31 * tall * own)
        };
        let centre = t.p + (out * reach + lee * (0.4 + lift) + Vec3::Y * lift) * h;
        let (rx, ry) = (rx * h, ry * h);
        let foot = t.p + out * 0.15 - Vec3::Y * 0.4;
        let head = centre + Vec3::Y * ry * 0.55;
        // A stem as a blade and a spray of twigs through the mass, so the
        // bare clump in winter is brush rather than nothing.
        let w = across * (0.09 + h * 0.02);
        wood.tri([foot - w, foot + w, head], [bark.map(|v| v * 0.6), bark, pale]);
        let fork = foot.lerp(head, 0.45);
        for j in 0..5 {
            let b = a + 0.6 + std::f32::consts::TAU * j as f32 / 5.;
            let end = centre
                + Vec3::new(b.cos() * rx * 0.85, ry * (0.25 + 0.5 * (j % 2) as f32), b.sin() * rx * 0.85);
            let side = Vec3::new(-b.sin(), 0., b.cos()) * (0.05 + h * 0.012);
            wood.tri([fork - side, fork + side, end], [bark, bark, twig]);
        }
        // A faceted dome: six points round the middle, three round a
        // flat top, and the underside drawn in to the stem.
        let tone = 0.84 + 0.3 * ((t.vary * 7. + k as f32 * 1.7).sin() * 0.5 + 0.5);
        let ring = |j: usize| {
            let b = a + std::f32::consts::TAU * j as f32 / 6.;
            let lump = 0.82 + 0.3 * ((b * 2.3 + t.vary * 11. + k as f32).sin() * 0.5 + 0.5);
            centre + Vec3::new(b.cos() * rx * lump, ry * 0.3 * (lump - 1.), b.sin() * rx * lump)
        };
        let cap = |i: usize| {
            let b = a + std::f32::consts::TAU * (2 * i + 1) as f32 / 6.;
            let lump = 0.85 + 0.3 * ((b * 1.7 + t.vary * 5. + k as f32).sin() * 0.5 + 0.5);
            centre
                + Vec3::new(b.cos() * rx * 0.5, ry * 0.86 * lump, b.sin() * rx * 0.5)
                + lee * h * 0.1
        };
        let under = centre - Vec3::Y * ry * 0.95 - out * reach * h * 0.4;
        let (top, side, low) = (tone * 1.14, tone * 0.8, tone * 0.42);
        g3(leaves, [cap(0), cap(1), cap(2)], [top, top * 0.96, top * 0.92]);
        for i in 0..3 {
            let (e0, e1, e2) = (ring(2 * i), ring(2 * i + 1), ring((2 * i + 2) % 6));
            let dim = side * (0.86 + 0.14 * ((i + k) % 3) as f32 / 2.);
            g3(leaves, [e0, cap(i), e1], [dim, top * 0.9, dim * 0.94]);
            g3(leaves, [e1, cap(i), e2], [dim * 0.94, top * 0.9, dim * 0.9]);
            g3(leaves, [e2, cap(i), cap((i + 1) % 3)], [dim * 0.9, top * 0.86, top * 0.9]);
        }
        for j in 0..6 {
            let (p, q) = (ring(j), ring((j + 1) % 6));
            g3(leaves, [q, under, p], [side * 0.74, low, side * 0.68]);
        }
    }
}

fn g3(g: &mut Geometry, p: [Vec3; 3], light: [f32; 3]) {
    g.tri(p, light.map(|v| [v, v, v]));
}

/// The leaves of one thicket, so the system below can turn and drop them.
#[derive(Component)]
pub struct Leaves {
    kind: Kind,
    late: bool,
}

#[derive(Resource)]
pub struct LeafMaterials([Handle<StandardMaterial>; 4]);

fn slot(kind: Kind, late: bool) -> usize {
    usize::from(kind == Kind::Willow) * 2 + usize::from(late)
}

/// Every tree of the island: where the land shelters or people planted
/// them, clear of roads, water, buildings and landmarks.
fn grow(feed: &crate::Feed, heights: &[f64], site: &Site, wetness: &super::Wetness) -> Vec<Tree> {
    let d = &feed.data;
    let mut lines = Lines::default();
    for route in &feed.network.routes {
        for pair in route.points.windows(2) {
            lines.add(
                Vec2::new(pair[0][0] as f32, pair[0][1] as f32),
                Vec2::new(pair[1][0] as f32, pair[1][1] as f32),
                11.,
            );
        }
    }
    for s in d.streets() {
        lines.add(
            Vec2::new(s.a[0] as f32, s.a[1] as f32),
            Vec2::new(s.b[0] as f32, s.b[1] as f32),
            if s.road { 10. } else { 7. },
        );
    }
    for (a, b, cells) in feed.view.drainage.channels() {
        // Keep trees out of the water along its winding course.
        let at = |k: u32| {
            let (x, z) = crate::streams::course(a, b, f64::from(k) / 6.);
            Vec2::new(x as f32, z as f32)
        };
        let clear = 4. + crate::streams::width(cells) as f32 * 0.5;
        for k in 0..6 {
            lines.add(at(k), at(k + 1), clear);
        }
    }
    for (x, z) in feed.view.drainage.pools().flat_map(|p| p.wet_vertices()) {
        let at = Vec2::new(x as f32, z as f32);
        lines.add(at, at, 34.);
    }
    for l in &d.landmarks {
        let at = Vec2::new(l.x as f32, l.y as f32);
        lines.add(at, at, 45.);
    }
    for (habitat, _) in &feed.view.wildlife {
        let at = Vec2::new(habitat.center[0] as f32, habitat.center[1] as f32);
        lines.add(at, at, 60.);
    }
    // Every room, yard, pitch and pad keeps a margin, wherever it stands.
    let rooms: Vec<(Vec2, f32)> = d
        .rooms
        .iter()
        .map(|r| {
            (
                crate::scene::center(r).xz(),
                (r.width.hypot(r.depth) * 0.5) as f32 + 9.,
            )
        })
        .collect();
    let mut yards = Lines::default();
    for &(c, r) in &rooms {
        yards.add(c, c, r);
    }
    // Surveyed here, before the rows are planted side by side.
    let wrecks = crate::wrecks::sites(feed);
    let keep = |p: Vec2| lines.clear(p) && yards.clear(p) && crate::wrecks::open_ground(wrecks, p);
    let ground = &feed.ground;
    let root = |x: f64, z: f64, y: [f32; 4], u: f32, v: f32| {
        let h = if super::in_patch(ground, x, z) {
            super::surface(ground, x, z) as f32
        } else if u + v <= 1. {
            y[0] + (y[1] - y[0]) * u + (y[2] - y[0]) * v
        } else {
            y[3] + (y[1] - y[3]) * (1. - v) + (y[2] - y[3]) * (1. - u)
        };
        (h > crate::water::LEVEL + 3.5).then_some(h)
    };
    let lee = shelter(heights, site.dims.0, site.dims.1);
    place(site, &lee, |x, z| wetness.at(x, z), keep, root)
}

/// Grow the island's woodland over the drawn ground.
pub(super) fn build(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    feed: &crate::Feed,
    heights: &[f64],
    site: Site,
    wetness: &super::Wetness,
) {
    if std::env::args().any(|a| a == "--no-flora") {
        return;
    }
    let trees = grow(feed, heights, &site, wetness);

    let evergreen = materials.add(StandardMaterial {
        cull_mode: None,
        double_sided: true,
        perceptual_roughness: 0.95,
        reflectance: 0.2,
        ..default()
    });
    let day = (feed.view.minute / 1440 % 365) as u32;
    let leafy = [
        (Kind::Alder, false),
        (Kind::Alder, true),
        (Kind::Willow, false),
        (Kind::Willow, true),
    ]
    .map(|(kind, late)| {
        materials.add(StandardMaterial {
            base_color: leaf(kind, late, day).unwrap_or(LinearRgba::WHITE).into(),
            cull_mode: None,
            double_sided: true,
            perceptual_roughness: 0.9,
            reflectance: 0.25,
            ..default()
        })
    });
    // A handful of models drawn many times over: every tree is one of
    // these, turned, stretched and set on its own ground. Exposed spruce
    // keep their flagged side to leeward, so only sheltered ones turn freely.
    let model = |kind, height, vary: f32, blown| Tree {
        p: Vec3::ZERO,
        kind,
        height,
        turn: vary * 5.,
        vary,
        blown,
        grade: Vec2::ZERO,
    };
    let mut spruces = Vec::new();
    for height in SPRUCE_MODELS {
        for blown in BLOWN {
            for v in 0..VARIANTS {
                let mut g = Geometry::default();
                spruce(&mut g, &model(Kind::Spruce, height, (v as f32 + 0.5) / VARIANTS as f32, blown));
                spruces.push(meshes.add(g.mesh()));
            }
        }
    }
    let mut thickets = Vec::new();
    for kind in [Kind::Alder, Kind::Willow] {
        for height in THICKET_MODELS {
            for v in 0..VARIANTS {
                let (mut wood, mut leaves) = (Geometry::default(), Geometry::default());
                let t = model(kind, height, (v as f32 + 0.5) / VARIANTS as f32, 0.3);
                thicket(&mut wood, &mut leaves, &t);
                thickets.push((meshes.add(wood.mesh()), meshes.add(leaves.mesh())));
            }
        }
    }
    let pick = |t: &Tree| ((t.vary * VARIANTS as f32) as usize).min(VARIANTS - 1);
    let mut floor = std::collections::BTreeMap::<(i32, i32), Geometry>::new();
    for t in &trees {
        let stretch = |model: f32| {
            let s = t.height / model;
            let wide = 0.9 + 0.2 * (t.turn * 3.).sin().abs();
            Vec3::new(s * wide, s, s * (1.9 - wide))
        };
        if t.kind == Kind::Spruce {
            let size = usize::from(t.height > 9.);
            let wind = BLOWN.iter().filter(|&&b| t.blown > b + 0.2).count();
            let turn = if wind == 0 { t.turn } else { (t.turn - 3.) * 0.12 };
            commands.spawn((
                Mesh3d(spruces[(size * BLOWN.len() + wind) * VARIANTS + pick(t)].clone()),
                MeshMaterial3d(evergreen.clone()),
                Transform::from_translation(t.p)
                    .with_rotation(Quat::from_rotation_y(turn))
                    .with_scale(stretch(SPRUCE_MODELS[size])),
            ));
            let key = (
                ((f64::from(t.p.x) - X0) / TILE) as i32,
                ((f64::from(t.p.z) - Y0) / TILE) as i32,
            );
            litter(floor.entry(key).or_default(), t, reach(t) * 0.8, hex(0x34321f));
        } else {
            let size = usize::from(t.height > 4.4);
            let kind = usize::from(t.kind == Kind::Willow);
            let (wood, leaves) = &thickets[(kind * THICKET_MODELS.len() + size) * VARIANTS + pick(t)];
            let at = Transform::from_translation(t.p)
                .with_rotation(Quat::from_rotation_y(t.turn))
                .with_scale(stretch(THICKET_MODELS[size]));
            commands.spawn((Mesh3d(wood.clone()), MeshMaterial3d(evergreen.clone()), at));
            // Half the thickets leaf late and drop early, so a stand
            // thins through spring and autumn rather than switching.
            let late = (t.turn * 7.).fract() > 0.5;
            commands.spawn((
                Mesh3d(leaves.clone()),
                MeshMaterial3d(leafy[slot(t.kind, late)].clone()),
                at,
                if leaf(t.kind, late, day).is_some() {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                },
                Leaves { kind: t.kind, late },
            ));
        }
    }
    // The litter under the spruce lies on each tree's own slope, so it is
    // drawn as part of the ground, a batch per tile.
    for g in floor.into_values() {
        commands.spawn((
            Mesh3d(meshes.add(g.mesh())),
            MeshMaterial3d(evergreen.clone()),
            Transform::default(),
            bevy::light::NotShadowCaster,
        ));
    }
    commands.insert_resource(LeafMaterials(leafy));
}

/// Turn the thickets' leaves with the day of the year: bud, summer green,
/// autumn colour, then bare branches until spring.
pub fn turn_leaves(
    feed: Res<crate::Feed>,
    view: Res<crate::View>,
    leafy: Option<Res<LeafMaterials>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut crowns: Query<(&Leaves, &mut Visibility)>,
    mut seen: Local<Option<u32>>,
) {
    let Some(leafy) = leafy else { return };
    let day = if view.atmosphere {
        crate::style::year_day(feed.view.minute)
    } else {
        172
    };
    if *seen == Some(day) {
        return;
    }
    *seen = Some(day);
    for (kind, late) in [
        (Kind::Alder, false),
        (Kind::Alder, true),
        (Kind::Willow, false),
        (Kind::Willow, true),
    ] {
        if let (Some(c), Some(m)) = (
            leaf(kind, late, day),
            materials.get_mut(&leafy.0[slot(kind, late)]),
        ) {
            m.base_color = c.into();
        }
    }
    for (l, mut v) in &mut crowns {
        let want = if leaf(l.kind, l.late, day).is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *v != want {
            *v = want;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// cargo test --offline -p sim_preview woodland_census -- --ignored --nocapture
    #[test]
    #[ignore = "builds the whole island's ground"]
    fn woodland_census() {
        use crate::terrain::*;
        let feed = crate::Feed::from_sim(42, sim_core::Sim::new(42, sim_core::VILLAGE), 0);
        let (nx, ny) = (((X1 - X0) / CELL) as usize + 1, ((Y1 - Y0) / CELL) as usize + 1);
        let (mut heights, gaps) = sample_rows(&feed.ground, nx, ny);
        fit_foundations(&feed.data, &mut heights, nx);
        let wetness = Wetness::from_drainage(&feed.view.drainage);
        let painted = paint_rows(&heights, &gaps, nx, ny, &[], Some(&wetness));
        let site = Site { seed: 42, dims: (nx, ny), pos: &painted.pos, gaps: &gaps, green: &painted.green };
        let lee = shelter(&heights, nx, ny);
        let land = heights.iter().filter(|&&h| h > 0.).count();
        let mut hist = [0usize; 8];
        for (k, &h) in heights.iter().enumerate() {
            if h > 5. {
                let s = lee[k];
                let b = [-8., -3., 0., 3., 6., 10., 16.].iter().filter(|&&e| s > e).count();
                hist[b] += 1;
            }
        }
        eprintln!("land vertices {land}; shelter histogram (<-8,-3,0,3,6,10,16<) {hist:?}");
        let trees = grow(&feed, &heights, &site, &wetness);
        let count = |k| trees.iter().filter(|t| t.kind == k).count();
        eprintln!(
            "trees {}: spruce {} alder {} willow {}",
            trees.len(),
            count(Kind::Spruce),
            count(Kind::Alder),
            count(Kind::Willow)
        );
        let near = |x: f32, z: f32, r: f32| {
            trees.iter().filter(|t| (t.p.x - x).hypot(t.p.z - z) < r).count()
        };
        eprintln!("within 500 m of Lantern Bay square: {}", near(260., 435., 500.));
        let mut tiles = std::collections::BTreeMap::<(i32, i32), usize>::new();
        for t in &trees {
            *tiles.entry(((t.p.x / 400.).floor() as i32, (t.p.z / 400.).floor() as i32)).or_default() += 1;
        }
        let mut dense: Vec<_> = tiles.into_iter().collect();
        dense.sort_by_key(|&(_, n)| std::cmp::Reverse(n));
        for ((x, z), n) in dense.iter().take(6) {
            eprintln!("densest 400 m square: {n} trees at x {} z {}", x * 400 + 200, z * 400 + 200);
        }
        eprintln!("400 m squares with trees: {}", dense.len());
        assert!(trees.len() > 5_000 && trees.len() <= MOST);
    }

    #[test]
    fn a_valley_is_sheltered_and_a_ridge_and_the_shore_are_not() {
        // A trough running along z between two 60 m ridges, then the sea.
        let (nx, ny) = (41, 21);
        let mut heights = vec![0.; nx * ny];
        for j in 0..ny {
            for i in 0..nx {
                heights[j * nx + i] = match i {
                    0..=9 => -20.,
                    10..=14 => 4.,
                    _ => 20. + 60. * ((i as f64 - 20.) * std::f64::consts::PI / 10.).cos().abs(),
                };
            }
        }
        let s = shelter(&heights, nx, ny);
        let at = |i: usize| s[10 * nx + i];
        assert!(at(25) > 12., "valley floor {}", at(25));
        assert!(at(20) < -12., "ridge {}", at(20));
        // A plain beside the sea: the water gives no shelter.
        let flat: Vec<f64> = (0..nx * ny).map(|k| if k % nx < 20 { -30. } else { 6. }).collect();
        let s = shelter(&flat, nx, ny);
        assert!(s[10 * nx + 21] < 0. && s[10 * nx + 35] == 0.);
    }

    #[test]
    fn spruce_keeps_to_shelter_and_thickets_to_wet_ground_and_grove_edges() {
        // Open moor, average noise: nothing.
        assert_eq!(stand(0., 60., 0.2, 900., 0.5, 0.5), (0., 0.));
        // A gentle dip is not enough for a grove.
        assert_eq!(stand(8., 60., 0.2, 900., 0.5, 0.5), (0., 0.));
        // A deep valley grows spruce; its wet floor does not.
        let (spruce, _) = stand(22., 60., 0.2, 900., 0.5, 0.5);
        assert!(spruce > 0.9);
        assert_eq!(stand(22., 60., 1., 900., 0.5, 0.5).0, 0.);
        // High ground, the shore and levelled settlement ground stay open.
        assert_eq!(stand(22., 300., 0.2, 900., 0.5, 0.5), (0., 0.));
        assert_eq!(stand(22., 3., 0.2, 900., 0.5, 0.5), (0., 0.));
        assert_eq!(stand(22., 60., 0.2, 10., 0.5, 0.5), (0., 0.));
        // A stream bank in a dip is thicket without spruce.
        let (spruce, thicket) = stand(9., 40., 0.8, 900., 0.5, 0.6);
        assert!(spruce == 0. && thicket > 0.5, "{spruce} {thicket}");
        // The half-sheltered edge of a grove is thicket too.
        let (spruce, thicket) = stand(15., 40., 0.1, 900., 0.5, 0.5);
        assert!(spruce == 0. && thicket > 0.4, "{spruce} {thicket}");
        // Beside a settlement a planted stand grows on open ground, in
        // patches, with a thicket hem.
        assert!(stand(0., 20., 0.2, 110., 0.5, 0.7).0 > 0.9);
        assert_eq!(stand(0., 20., 0.2, 110., 0.5, 0.3), (0., 0.));
        let (spruce, thicket) = stand(0., 20., 0.2, 110., 0.5, 0.54);
        assert!(spruce < 0.2 && thicket > 0.4, "{spruce} {thicket}");
    }

    #[test]
    fn thickets_bud_turn_and_go_bare_while_spruce_stays_green() {
        for day in 0..365 {
            assert!(leaf(Kind::Spruce, false, day).is_some());
        }
        for kind in [Kind::Alder, Kind::Willow] {
            assert!(leaf(kind, false, 10).is_none(), "bare in January");
            assert!(leaf(kind, true, 340).is_none(), "bare in December");
            let summer = leaf(kind, false, 190).unwrap();
            let autumn = leaf(kind, false, 290).unwrap();
            assert!(summer.green > summer.red, "{kind:?} summer is green");
            assert!(autumn.red > autumn.green, "{kind:?} autumn is warm");
            // The late half is out for a shorter season than the early half.
            let out = |late| (0..365).filter(|&d| leaf(kind, late, d).is_some()).count();
            assert!(out(true) + 20 < out(false));
            // The year wraps without a jump: a leaf on day 365 is day 0's.
            assert_eq!(leaf(kind, false, 365), leaf(kind, false, 0));
        }
    }
}
