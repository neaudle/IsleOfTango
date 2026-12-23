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

struct Geometry {
    p: Vec<[f32; 3]>,
    c: Vec<[f32; 4]>,
}

impl Geometry {
    fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, rgb: [f32; 4]) {
        self.p.extend([a.to_array(), b.to_array(), c.to_array()]);
        self.c.extend([rgb; 3]);
    }

    fn plant(&mut self, plant: Plant, day: u32) {
        let Plant {
            p,
            form,
            roll,
            scale,
        } = plant;
        let rgb = |hex| crate::scene::color(hex).to_linear().to_f32_array();
        let season = day % 365;
        let heath_leaf = if (60..120).contains(&season) {
            0x68724a
        } else if (120..240).contains(&season) {
            0x687b48
        } else if (240..320).contains(&season) {
            0x8b6846
        } else {
            0x847654
        };
        if form == 1 || form == 3 {
            // Low crowberry mound, dark underneath and olive on the sunward facets.
            let top = p + if form == 3 {
                Vec3::new(roll.cos() * 0.28, 0.94, roll.sin() * 0.28)
            } else {
                Vec3::Y * 0.76
            } * scale;
            for j in 0..6 {
                let a = roll + std::f32::consts::TAU * j as f32 / 6.;
                let b = a + std::f32::consts::TAU / 6.;
                let rim = |v: f32| p + Vec3::new(v.cos() * 1.15, 0.13, v.sin() * 0.83) * scale;
                self.tri(
                    rim(a),
                    top,
                    rim(b),
                    rgb(if form == 3 {
                        [0x565359, 0x686569, 0x827c71][j % 3]
                    } else if j % 2 == 0 {
                        // Crowberry holds its dark, wet underside in winter;
                        // the exposed facets follow the island's season.
                        heath_leaf
                    } else {
                        if season < 60 || season >= 320 {
                            0x685e43
                        } else if season >= 240 {
                            0x786047
                        } else {
                            0x657b41
                        }
                    }),
                );
            }
            return;
        }
        let petals = form == 2 && crate::kenney::flowers_out(u64::from(day) * 1440);
        for j in 0..6 {
            let a = roll + 2.39996 * j as f32;
            let axis = Vec3::new(a.cos(), 0., a.sin());
            let cross = Vec3::new(-axis.z, 0., axis.x);
            let root = p + axis * (0.08 + (j % 3) as f32 * 0.11) * scale;
            let bend = roll + j as f32 * 1.73;
            let lean = Vec3::new(bend.cos() * 0.12, 0., bend.sin() * 0.12);
            let mid =
                root + (Vec3::Y * (0.34 + (j % 3) as f32 * 0.08) + axis * 0.12 + lean) * scale;
            let tip = root
                + (Vec3::Y * (0.62 + (j % 3) as f32 * 0.13)
                    + axis * (0.38 + (j % 2) as f32 * 0.12)
                    + lean)
                    * scale;
            let w = cross * (0.09 + roll.sin().abs() * 0.045) * scale;
            let green = rgb(if j % 3 == 0 { 0x829055 } else { 0x667943 });
            // Two overlapping, bent leaves make a fan rather than a ring of
            // identical arrowheads. Separate facets catch the existing light.
            self.tri(root - w, root + w, mid + w * 0.55, green);
            self.tri(root - w, mid + w * 0.55, mid - w * 0.55, green);
            self.tri(mid - w * 0.55, mid + w * 0.55, tip, green);
            if petals && j < 3 {
                // Small, softly lobed petals: a seasonal fleck above the
                // blades, never a year-round pink triangle on the heath.
                let side = cross * 0.085 * scale;
                let centre = tip + Vec3::Y * 0.02 * scale;
                let outer = tip + Vec3::Y * 0.16 * scale + axis * 0.02 * scale;
                let petal = if season < 195 { 0xd9c79b } else { 0xd3acc5 };
                self.tri(centre - side, centre + side, outer, rgb(petal));
                self.tri(
                    centre + side,
                    centre - side,
                    centre + Vec3::Y * 0.09 * scale,
                    rgb(petal),
                );
            }
        }
    }
}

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
    let day = (feed.view.minute / 1440 % 365) as u32;
    let mut tiles = std::collections::BTreeMap::new();
    for p in plants {
        let key = (
            ((p.p.x as f64 - X0) / 1400.) as i32,
            ((p.p.z as f64 - Y0) / 1400.) as i32,
        );
        tiles
            .entry(key)
            .or_insert_with(|| Geometry {
                p: Vec::new(),
                c: Vec::new(),
            })
            .plant(p, day);
    }
    let mat = materials.add(StandardMaterial {
        cull_mode: None,
        perceptual_roughness: 0.96,
        ..default()
    });
    for batch in tiles.into_values() {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, batch.p)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, batch.c);
        mesh.compute_flat_normals();
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(mat.clone()),
            Transform::default(),
            NotShadowCaster,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plants_are_seeded_and_respect_land_and_clearance() {
        let n = 23;
        let positions: Vec<_> = (0..n * n)
            .map(|i| {
                [
                    (i % n) as f32 * CELL as f32,
                    12.,
                    (i / n) as f32 * CELL as f32,
                ]
            })
            .collect();
        let green = vec![1.; positions.len()];
        let mut land = vec![true; positions.len()];
        for (i, yes) in land.iter_mut().enumerate() {
            if i % n < 5 {
                *yes = false;
            }
        }
        let run = |seed| {
            scatter(seed, n, n, &positions, &green, &land, |at| {
                at.y >= 4. * CELL as f32
            })
        };
        let a = run(42);
        assert!(!a.is_empty());
        // Keep the denser scatter intentional: regressions back to the old
        // near-empty 3.5–27.5% gate made open ground look almost bare.
        assert!(
            a.len() > 350,
            "seeded meadow unexpectedly sparse: {}",
            a.len()
        );
        assert_eq!(a, run(42));
        assert_ne!(a, run(43));
        assert!(a.iter().all(|p| p.p.x >= 5. * CELL as f32
            && p.p.z >= 4. * CELL as f32
            && (p.p.y - 11.88).abs() < 0.001));
    }

    #[test]
    fn sample_matches_both_rendered_triangles() {
        let y = [0., 2., 4., 10.];
        assert_eq!(sample(y, 0.25, 0.25), 1.5);
        assert_eq!(sample(y, 0.75, 0.75), 6.5);
    }
}
