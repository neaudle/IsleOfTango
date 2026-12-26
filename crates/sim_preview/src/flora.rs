//! Seeded, render-only Aleutian heath. No plants become inventory or path obstacles.
use super::{CELL, X0, Y0};
use bevy::{asset::RenderAssetUsages, light::NotShadowCaster, mesh::PrimitiveTopology, prelude::*};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Plant {
    p: Vec3,
    form: usize,
    roll: f32,
    scale: f32,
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
    c: Vec<[f32; 4]>,
}

impl Geometry {
    fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, rgb: [f32; 4]) {
        self.p.extend([a.to_array(), b.to_array(), c.to_array()]);
        self.c.extend([rgb; 3]);
    }
}

fn grey(v: f32) -> [f32; 4] {
    [v, v, v, 1.]
}

/// Add one plant's triangles to the batches of its tile, by part.
fn plant(parts: &mut [Geometry; 4], plant: Plant) {
    let Plant {
        p,
        form,
        roll,
        scale,
    } = plant;
    let rgb = |hex| crate::scene::color(hex).to_linear().to_f32_array();
    if form == 1 || form == 3 {
        // Low crowberry mound (or a basalt knuckle): dark facets beside lit ones.
        let top = p + if form == 3 {
            Vec3::new(roll.cos() * 0.28, 0.94, roll.sin() * 0.28)
        } else {
            Vec3::Y * 0.76
        } * scale;
        for j in 0..6 {
            let a = roll + std::f32::consts::TAU * j as f32 / 6.;
            let b = a + std::f32::consts::TAU / 6.;
            let rim = |v: f32| p + Vec3::new(v.cos() * 1.15, 0.13, v.sin() * 0.83) * scale;
            if form == 3 {
                let c = rgb([0x565359, 0x686569, 0x827c71][j % 3]);
                parts[Part::Stone as usize].tri(rim(a), top, rim(b), c);
            } else {
                let c = grey([0.78, 1., 0.88][j % 3]);
                parts[Part::Shrub as usize].tri(rim(a), top, rim(b), c);
            }
        }
        return;
    }
    for j in 0..6 {
        let a = roll + 2.39996 * j as f32;
        let axis = Vec3::new(a.cos(), 0., a.sin());
        let cross = Vec3::new(-axis.z, 0., axis.x);
        let root = p + axis * (0.08 + (j % 3) as f32 * 0.11) * scale;
        let bend = roll + j as f32 * 1.73;
        let lean = Vec3::new(bend.cos() * 0.12, 0., bend.sin() * 0.12);
        let mid = root + (Vec3::Y * (0.34 + (j % 3) as f32 * 0.08) + axis * 0.12 + lean) * scale;
        let tip = root
            + (Vec3::Y * (0.62 + (j % 3) as f32 * 0.13)
                + axis * (0.38 + (j % 2) as f32 * 0.12)
                + lean)
                * scale;
        let w = cross * (0.09 + roll.sin().abs() * 0.045) * scale;
        let green = grey(if j % 3 == 0 { 1. } else { 0.8 });
        // Two overlapping, bent leaves make a fan rather than a ring of
        // identical arrowheads. Separate facets catch the existing light.
        let blade = &mut parts[Part::Blade as usize];
        blade.tri(root - w, root + w, mid + w * 0.55, green);
        blade.tri(root - w, mid + w * 0.55, mid - w * 0.55, green);
        blade.tri(mid - w * 0.55, mid + w * 0.55, tip, green);
        if form == 2 && j < 3 {
            // Small, softly lobed petals: a seasonal fleck above the
            // blades, never a year-round pink triangle on the heath.
            let side = cross * 0.085 * scale;
            let centre = tip + Vec3::Y * 0.02 * scale;
            let outer = tip + Vec3::Y * 0.16 * scale + axis * 0.02 * scale;
            let petal = rgb([0xd9c79b, 0xd3acc5, 0x7d6cc4, 0xe0b53a][(roll * 7.3) as usize % 4]);
            let petals = &mut parts[Part::Petal as usize];
            petals.tri(centre - side, centre + side, outer, petal);
            petals.tri(
                centre + side,
                centre - side,
                centre + Vec3::Y * 0.09 * scale,
                petal,
            );
        }
    }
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
                let patch = roll(
                    feed.seed,
                    x.div_euclid(4) as usize,
                    z.div_euclid(4) as usize,
                    908,
                );
                if noise(903) > 0.13 + patch * patch * 0.72 {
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
                let rock = noise(904) < 0.18;
                let turn = noise(905) * std::f32::consts::TAU;
                for k in 0..3 {
                    let a = turn + k as f32 * 2.4;
                    let offset = Vec3::new(a.cos(), 0., a.sin()) * k as f32 * 0.76;
                    let scale = (0.85 + noise(910 + k) * 0.95) * (1. - 0.2 * k as f32);
                    plants.push(Plant {
                        p: Vec3::new(point.x, y - 0.14, point.y) + offset,
                        form: if rock {
                            3
                        } else if k == 2 {
                            0
                        } else {
                            1
                        },
                        roll: a,
                        scale,
                    });
                }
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
            let mut mesh = Mesh::new(
                PrimitiveTopology::TriangleList,
                RenderAssetUsages::default(),
            )
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, batch.p)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, batch.c);
            mesh.compute_flat_normals();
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
