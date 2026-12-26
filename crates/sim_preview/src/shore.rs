//! What the sea leaves on a beach and what it cannot move: boulders standing
//! in the tide, dark and weed-hung below high water and barnacled at the
//! line, and bleached driftwood stranded along the wrack. The islands grow
//! no timber to speak of, so every log on a beach came from somewhere else.
//!
//! The beach itself (wet sand, cobbles, rockweed, the wrack line) is drawn
//! per pixel by `turf.wgsl`; this adds the things that stand up from it, so
//! a shore has a silhouette at eye level. Round each settlement only: a
//! coast nobody walks keeps its bare strand. Presentation only.
use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;

use crate::Feed;

/// Metres between the points of shore that are tried.
const STEP: f32 = 7.;
/// How far beyond a settlement's own rooms its shore is dressed.
const REACH: f32 = 420.;
/// High water above the datum (`tides.rs`: 0.6 m, more at springs).
const HIGH_WATER: f32 = 0.76;

#[derive(Default)]
pub(crate) struct Geometry {
    p: Vec<[f32; 3]>,
    n: Vec<[f32; 3]>,
    c: Vec<[f32; 4]>,
}

impl Geometry {
    /// A flat facet facing away from `inside`.
    fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, inside: Vec3, rgb: [f32; 3]) {
        let mut n = (b - a).cross(c - a).normalize_or_zero();
        let (mut b, mut c) = (b, c);
        if n.dot((a + b + c) / 3. - inside) < 0. {
            n = -n;
            std::mem::swap(&mut b, &mut c);
        }
        self.p.extend([a.to_array(), b.to_array(), c.to_array()]);
        self.n.extend([n.to_array(); 3]);
        self.c.extend([[rgb[0], rgb[1], rgb[2], 1.]; 3]);
    }
    pub(crate) fn triangles(&self) -> usize {
        self.p.len() / 3
    }
    /// Lowest and highest point, metres.
    #[cfg(test)]
    fn span_y(&self) -> (f32, f32) {
        self.p
            .iter()
            .fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p[1]), hi.max(p[1])))
    }
    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.p)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.n)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.c)
    }
}

/// A repeatable number in 0..1 for lattice point `(x, z)`.
fn roll(seed: u64, x: i32, z: i32, salt: u64) -> f32 {
    let mut h = seed
        ^ (x as i64 as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ (z as i64 as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f)
        ^ salt.wrapping_mul(0x1656_67b1_9e37_79f9);
    h ^= h >> 31;
    h = h.wrapping_mul(0x7fb5_d329_728e_a185);
    h ^= h >> 27;
    h = h.wrapping_mul(0x81da_def4_bc2d_d44d);
    h ^= h >> 33;
    (h >> 40) as f32 / (1u64 << 24) as f32
}

/// A smooth field in 0..1 that changes over `scale` metres: where a shore
/// is rocky, and where the drift comes ashore.
fn field(seed: u64, at: Vec2, scale: f32, salt: u64) -> f32 {
    let p = at / scale;
    let (i, f) = (p.floor(), p - p.floor());
    let u = f * f * (Vec2::splat(3.) - 2. * f);
    let v = |dx: i32, dz: i32| roll(seed, i.x as i32 + dx, i.y as i32 + dz, salt);
    let (a, b) = (v(0, 0) + (v(1, 0) - v(0, 0)) * u.x, v(0, 1) + (v(1, 1) - v(0, 1)) * u.x);
    a + (b - a) * u.y
}

fn lin(hex: u32) -> [f32; 3] {
    let c = crate::scene::color(hex).to_linear();
    [c.red, c.green, c.blue]
}

/// What a facet of shore rock wears at `above` metres over the datum: black
/// weed where every tide covers it, a pale barnacle band at high water, bare
/// grey basalt above, lighter where it faces the sky.
fn rock_tone(above: f32, up: f32, k: usize) -> [f32; 3] {
    let base = if above < HIGH_WATER - 0.3 {
        lin([0x23221c, 0x2b2a1f, 0x1d1e1b][k % 3])
    } else if above < HIGH_WATER + 0.1 {
        lin([0x6f6c60, 0x66645b, 0x7a766a][k % 3])
    } else {
        lin([0x4f4d50, 0x5a5759, 0x454348][k % 3])
    };
    let light = 0.78 + 0.34 * up.max(0.);
    base.map(|v| v * light)
}

/// A boulder: a twelve-cornered lump pushed in and out at each corner,
/// a third of it in the beach. `datum` is the sea's own height.
fn boulder(out: &mut Geometry, at: Vec3, size: Vec3, turn: f32, datum: f32, id: (u64, i32, i32)) {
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
    let spin = Quat::from_rotation_y(turn) * Quat::from_rotation_x(roll(id.0, id.1, id.2, 40) * 0.9);
    let centre = at + Vec3::Y * size.y * 0.3;
    let corner: [Vec3; 12] = std::array::from_fn(|k| {
        let v = spin * (Vec3::from(CORNERS[k]) / 1.902) * (0.72 + 0.5 * roll(id.0, id.1, id.2, 50 + k as u64));
        centre + v * size
    });
    for (f, [a, b, c]) in FACES.into_iter().enumerate() {
        let (a, b, c) = (corner[a], corner[b], corner[c]);
        let mid = (a + b + c) / 3.;
        let up = (b - a).cross(c - a).normalize_or_zero().y.abs() * (mid.y - centre.y).signum();
        out.tri(a, b, c, centre, rock_tone(mid.y - datum, up, f + id.1.rem_euclid(3) as usize));
    }
}

/// A stranded log: a bleached trunk lying from `a` to `b`, a little bent,
/// thicker at the butt, sometimes with the stump of a root or a branch.
fn log(out: &mut Geometry, a: Vec3, b: Vec3, radius: f32, id: (u64, i32, i32)) {
    const SIDES: usize = 6;
    let r = |salt| roll(id.0, id.1, id.2, salt);
    let along = (b - a).normalize_or(Vec3::X);
    let side = along.cross(Vec3::Y).normalize_or(Vec3::Z);
    let over = side.cross(along);
    let mid = (a + b) * 0.5 + side * (r(70) - 0.5) * a.distance(b) * 0.12 + Vec3::Y * radius * 0.15;
    let stations = [(a, radius), (mid, radius * 0.88), (b, radius * (0.55 + 0.25 * r(71)))];
    let silver = [0xb9b2a4, 0xa9a294, 0xc4beb1, 0x9c958a];
    let ring = |centre: Vec3, rad: f32, k: usize| {
        let t = std::f32::consts::TAU * k as f32 / SIDES as f32 + r(72);
        centre + (side * t.cos() + over * t.sin() * 0.86) * rad + Vec3::Y * rad * 0.62
    };
    for s in 0..2 {
        let ((p0, r0), (p1, r1)) = (stations[s], stations[s + 1]);
        let axis = (p0 + p1) * 0.5 + Vec3::Y * (r0 + r1) * 0.31;
        for k in 0..SIDES {
            let (q0, q1) = (ring(p0, r0, k), ring(p0, r0, k + 1));
            let (s0, s1) = (ring(p1, r1, k), ring(p1, r1, k + 1));
            let up = ((q0 + q1 + s0) / 3. - axis).normalize_or_zero().y;
            // Weathered silver above, damp and dark where it lies on the beach.
            let tone = lin(silver[(k + s + id.1.rem_euclid(4) as usize) % 4]).map(|v| v * (0.62 + 0.42 * up.max(-0.4)));
            out.tri(q0, s0, q1, axis, tone);
            out.tri(q1, s0, s1, axis, tone);
        }
    }
    // The sawn or broken ends, paler heartwood.
    for (s, toward) in [(0, -along), (2, along)] {
        let (p, rad) = stations[s];
        let hub = p + Vec3::Y * rad * 0.62 + toward * rad * 0.15;
        for k in 0..SIDES {
            out.tri(hub, ring(p, rad, k), ring(p, rad, k + 1), p + Vec3::Y * rad * 0.62 - toward, lin(0xcbbfa6));
        }
    }
    // A snag standing off the trunk.
    if r(73) < 0.55 {
        let foot = a.lerp(b, 0.25 + 0.5 * r(74)) + Vec3::Y * radius * 0.9;
        let way = (side * (r(75) - 0.5) * 2. + Vec3::Y * (0.5 + r(76)) + along * (r(77) - 0.5)).normalize();
        let tip = foot + way * radius * (2.2 + 3. * r(78));
        let across = way.cross(along).normalize_or(side) * radius * 0.3;
        let fore = across.cross(way).normalize_or(along) * radius * 0.3;
        let tone = lin(0xa39c8f);
        out.tri(foot - across, foot + across, tip, foot - fore * 4., tone);
        out.tri(foot - fore, foot + fore, tip, foot - across * 4., tone.map(|v| v * 0.85));
    }
}

/// What stands on one tried point of shore, if anything.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Find {
    /// A boulder this many metres through.
    Rock(f32),
    /// A log this long, metres.
    Log(f32),
}

/// What the point `(x, z)` of a lattice holds, given its height above the
/// datum and how steeply the beach falls there. Rocks keep to rocky
/// stretches and to the tide's reach; drift lies in a narrow band at and
/// just above high water, thickest where the drift comes ashore. Pure.
pub(crate) fn find(seed: u64, x: i32, z: i32, above: f32, fall: f32) -> Option<Find> {
    let at = Vec2::new(x as f32, z as f32) * STEP;
    let r = |salt| roll(seed, x, z, salt);
    let rocky = field(seed, at, 85., 11);
    let rocks = (-0.9..1.5).contains(&above)
        && r(1) < 0.05 + 0.6 * ((rocky - 0.42) * 3.).clamp(0., 1.) + (fall - 0.25).clamp(0., 0.3);
    if rocks {
        // Mostly knee-high; now and then one to shelter behind.
        let big = r(2);
        return Some(Find::Rock(0.35 + 0.9 * big * big + if r(3) > 0.94 { 1.3 } else { 0. }));
    }
    let drift = field(seed, at, 130., 12);
    let band = (HIGH_WATER - 0.05..HIGH_WATER + 0.9).contains(&above) && fall < 0.3;
    if band && r(4) < 0.03 + 0.3 * ((drift - 0.5) * 4.).clamp(0., 1.) {
        return Some(Find::Log(1.6 + 5.5 * r(5) * r(6)));
    }
    None
}

pub fn build(
    mut commands: Commands,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if std::env::args().any(|a| a == "--no-flora") {
        return;
    }
    let d = &feed.data;
    let datum = crate::water::LEVEL;
    let ground = |p: Vec2| crate::terrain::standing_surface(&feed.ground, p.x as f64, p.y as f64) as f32;
    // Where people stand, walk and work: nothing is stranded in a room, on
    // a quay or across a lane.
    let rooms: Vec<(Vec2, f32)> = d
        .rooms
        .iter()
        .filter(|r| r.z == 0.)
        .map(|r| (crate::scene::center(r).xz(), (r.width.hypot(r.depth) * 0.5) as f32 + 3.))
        .collect();
    let lanes: Vec<(Vec2, Vec2)> = d
        .streets()
        .iter()
        .map(|s| (Vec2::new(s.a[0] as f32, s.a[1] as f32), Vec2::new(s.b[0] as f32, s.b[1] as f32)))
        .chain(feed.network.routes.iter().flat_map(|r| {
            r.points
                .windows(2)
                .map(|w| (Vec2::new(w[0][0] as f32, w[0][1] as f32), Vec2::new(w[1][0] as f32, w[1][1] as f32)))
        }))
        .collect();
    // The seals' own sand is theirs.
    let hauled: Vec<Vec2> = feed
        .view
        .wildlife
        .iter()
        .filter(|(site, _)| site.fauna == sim_core::ecology::Fauna::Seals)
        .map(|(site, _)| Vec2::new(site.center[0] as f32, site.center[1] as f32))
        .collect();
    let material = materials.add(StandardMaterial {
        perceptual_roughness: 0.9,
        reflectance: 0.25,
        ..default()
    });
    let mut seen = std::collections::BTreeSet::new();
    for town in &d.settlements {
        let mine: Vec<Vec2> = d
            .rooms
            .iter()
            .filter(|r| r.town == town.key)
            .map(|r| crate::scene::center(r).xz())
            .collect();
        let Some(low) = mine.iter().copied().reduce(Vec2::min) else {
            continue;
        };
        let high = mine.iter().copied().reduce(Vec2::max).unwrap_or(low);
        let (start, end) = (
            ((low - REACH) / STEP).floor().as_ivec2(),
            ((high + REACH) / STEP).ceil().as_ivec2(),
        );
        let near: Vec<&(Vec2, f32)> = rooms
            .iter()
            .filter(|(c, _)| c.cmpge(low - REACH - 80.).all() && c.cmple(high + REACH + 80.).all())
            .collect();
        let roads: Vec<&(Vec2, Vec2)> = lanes
            .iter()
            .filter(|(a, b)| {
                a.max(*b).cmpge(low - REACH - 10.).all() && a.min(*b).cmple(high + REACH + 10.).all()
            })
            .collect();
        let mut g = Geometry::default();
        // A coarse pass finds the cells the shore runs through; only those
        // are looked at closely.
        const COARSE: i32 = 4;
        for cx in (start.x..=end.x).step_by(COARSE as usize) {
            for cz in (start.y..=end.y).step_by(COARSE as usize) {
                let mid = Vec2::new(cx as f32 + COARSE as f32 * 0.5, cz as f32 + COARSE as f32 * 0.5) * STEP;
                let h = ground(mid) - datum;
                if !(-6. ..9.).contains(&h) {
                    continue;
                }
                for x in cx..cx + COARSE {
                    for z in cz..cz + COARSE {
                        if !seen.insert((x, z)) {
                            continue;
                        }
                        let id = (feed.seed, x, z);
                        let jitter = Vec2::new(roll(feed.seed, x, z, 20), roll(feed.seed, x, z, 21)) - 0.5;
                        let p = (Vec2::new(x as f32, z as f32) + jitter * 0.9) * STEP;
                        let y = ground(p);
                        let above = y - datum;
                        if !(-0.9..HIGH_WATER + 0.9).contains(&above) {
                            continue;
                        }
                        let slope = Vec2::new(
                            ground(p + Vec2::X * 1.5) - ground(p - Vec2::X * 1.5),
                            ground(p + Vec2::Y * 1.5) - ground(p - Vec2::Y * 1.5),
                        ) / 3.;
                        let Some(found) = find(feed.seed, x, z, above, slope.length()) else {
                            continue;
                        };
                        if near.iter().any(|(c, r)| c.distance(p) < *r)
                            || hauled.iter().any(|c| c.distance(p) < 70.)
                            || feed.ground.kernel.gap(p.x as f64, p.y as f64) < 6.
                            || roads.iter().any(|(a, b)| {
                                let v = *b - *a;
                                let t = ((p - *a).dot(v) / v.length_squared().max(0.001)).clamp(0., 1.);
                                p.distance(*a + v * t) < 7.
                            })
                        {
                            continue;
                        }
                        let turn = roll(feed.seed, x, z, 22) * std::f32::consts::TAU;
                        match found {
                            Find::Rock(size) => {
                                let squat = 0.55 + 0.35 * roll(feed.seed, x, z, 23);
                                let lie = Vec3::new(size, size * squat, size * (0.7 + 0.3 * roll(feed.seed, x, z, 24)));
                                boulder(&mut g, Vec3::new(p.x, y - size * squat * 0.3, p.y), lie, turn, datum, id);
                                // Its smaller neighbours, fallen from the same place.
                                for k in 0..(roll(feed.seed, x, z, 25) * 3.4) as u64 {
                                    let a = turn + k as f32 * 2.4;
                                    let q = p + Vec2::new(a.cos(), a.sin()) * size * (0.8 + 0.5 * k as f32);
                                    let small = size * (0.28 + 0.3 * roll(feed.seed, x, z, 26 + k));
                                    boulder(
                                        &mut g,
                                        Vec3::new(q.x, ground(q) - small * 0.25, q.y),
                                        Vec3::new(small, small * 0.7, small),
                                        a,
                                        datum,
                                        (feed.seed ^ (k + 1), x, z),
                                    );
                                }
                            }
                            Find::Log(length) => {
                                // The sea lays them along the shore, near enough.
                                let along = if slope.length() > 0.01 {
                                    slope.perp().normalize()
                                } else {
                                    Vec2::from_angle(turn)
                                };
                                let way = Vec2::from_angle((roll(feed.seed, x, z, 27) - 0.5) * 0.9).rotate(along);
                                let (a, b) = (p - way * length * 0.5, p + way * length * 0.5);
                                let (ya, yb) = (ground(a), ground(b));
                                // Not out over the water, nor bridging a hollow.
                                if ya - datum < HIGH_WATER - 0.2 || yb - datum < HIGH_WATER - 0.2 {
                                    continue;
                                }
                                let radius = (0.09 + 0.028 * length) * (0.8 + 0.5 * roll(feed.seed, x, z, 28));
                                let sunk = radius * 0.5;
                                log(&mut g, Vec3::new(a.x, ya - sunk, a.y), Vec3::new(b.x, yb - sunk, b.y), radius, id);
                            }
                        }
                    }
                }
            }
        }
        if g.triangles() == 0 {
            continue;
        }
        commands.spawn((
            Name::new(format!("Shore: {}", town.name)),
            Mesh3d(meshes.add(g.mesh())),
            MeshMaterial3d(material.clone()),
            Transform::default(),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Drift is stranded at and above high water and nowhere else; rocks
    /// stand from below low water to the top of the tide's reach.
    #[test]
    fn drift_lies_above_the_tide_and_rocks_in_it() {
        let (mut logs, mut rocks) = (0, 0);
        for x in 0..300 {
            for z in 0..40 {
                for (above, fall) in [(-0.5, 0.1), (0.3, 0.1), (1.0, 0.1), (1.4, 0.1), (3.0, 0.1), (-2.0, 0.1)] {
                    match find(42, x, z, above, fall) {
                        Some(Find::Log(length)) => {
                            logs += 1;
                            assert!(above >= HIGH_WATER - 0.05, "a log lies in the tide at {above}");
                            assert!((1.5..=7.2).contains(&length), "{length}");
                        }
                        Some(Find::Rock(size)) => {
                            rocks += 1;
                            assert!((-0.9..1.5).contains(&above));
                            assert!((0.3..=2.6).contains(&size), "{size}");
                        }
                        None => {}
                    }
                }
            }
        }
        // Enough to notice along a shore, never a wall of either.
        let tried = 300 * 40 * 4;
        assert!(rocks > tried / 40 && rocks < tried / 2, "{rocks} rocks");
        assert!(logs > 150 && logs < rocks, "{logs} logs");
    }

    /// A shore has bare stretches and rocky ones, not an even sprinkle.
    #[test]
    fn rocks_keep_to_rocky_stretches() {
        let count = |x0: i32| {
            (x0..x0 + 12)
                .flat_map(|x| (0..12).map(move |z| (x, z)))
                .filter(|&(x, z)| matches!(find(42, x, z, 0.2, 0.1), Some(Find::Rock(_))))
                .count()
        };
        let stretches: Vec<usize> = (0..40).map(|k| count(k * 12)).collect();
        let (least, most) = (stretches.iter().min().unwrap(), stretches.iter().max().unwrap());
        assert!(*least <= 14 && *most >= 60, "{least}..{most} of 144");
    }

    /// A boulder stands out of the beach and is rooted in it; a log lies low.
    #[test]
    fn a_boulder_stands_and_a_log_lies() {
        let mut g = Geometry::default();
        boulder(&mut g, Vec3::ZERO, Vec3::new(1., 0.7, 0.9), 0.4, 0., (42, 3, 5));
        assert_eq!(g.triangles(), 20);
        let (lo, hi) = g.span_y();
        assert!(lo < 0. && hi > 0.3 && hi < 0.9, "{lo}..{hi}");
        let mut g = Geometry::default();
        log(&mut g, Vec3::ZERO, Vec3::new(5., 0., 0.), 0.2, (42, 3, 5));
        let (lo, hi) = g.span_y();
        assert!(lo >= -0.05 && hi < 1.6, "{lo}..{hi}");
    }

    /// Black weed below the tide, a pale barnacle band at high water, grey
    /// basalt above: a rock shows how far the sea comes.
    #[test]
    fn a_rock_shows_the_tide_line() {
        let bright = |c: [f32; 3]| c[0] + c[1] + c[2];
        let (weed, band, dry) = (rock_tone(-0.2, 1., 0), rock_tone(HIGH_WATER, 1., 0), rock_tone(1.6, 1., 0));
        assert!(bright(weed) < bright(dry) && bright(dry) < bright(band));
    }
}
