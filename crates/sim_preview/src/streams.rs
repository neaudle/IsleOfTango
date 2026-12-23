//! Catchment-fed stream ribbons and standing water clipped to the terrain.
//! Falls and cascades interrupt steep reaches at their lips and pools.
//! The broad Kettle Reach burn keeps its gravel bed and shaded banks.
use crate::Feed;
use bevy::asset::RenderAssetUsages;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::math::DVec2;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use sim_core::geography::{Pool, Spillway};
use std::collections::{BTreeMap, BTreeSet};

/// Drainage cells a channel must gather before it is drawn as a stream.
pub const MIN_CELLS: u32 = 28;
/// Extra water width, and the gravel showing beyond the water on both sides
/// together, of a stream drawn to be followed from afar (metres).
const BROAD_WATER: f64 = 3.5;
const BROAD_BED: f64 = 9.;

fn wobble(x: f64, z: f64) -> f64 {
    ((x * 0.043).sin() + (z * 0.037 + 1.3).sin() + (x * 0.011 + z * 0.017).sin()) * 0.5
}

/// The shared, gently meandering centreline for ribbons, banks and falls.
/// Surveyed runs retain their generous 14 m bends. Short drainage links get
/// a proportionally smaller curve so even a 40 m reach does not read as a
/// ruler-straight rope laid across the slope.
pub fn course(a: (f64, f64), b: (f64, f64), t: f64) -> (f64, f64) {
    let (dx, dz) = (b.0 - a.0, b.1 - a.1);
    let len = dx.hypot(dz).max(1.);
    let (nx, nz) = (-dz / len, dx / len);
    let surveyed = [a.0, a.1, b.0, b.1].into_iter().all(|v| v % 200. == 0.);
    let scale = if surveyed { 14. } else { len.min(200.) * 0.05 };
    let envelope = (std::f64::consts::PI * t).sin().powi(2);
    let off = wobble(a.0 + dx * t, a.1 + dz * t) * scale * envelope;
    (a.0 + dx * t + nx * off, a.1 + dz * t + nz * off)
}

/// Uneven banks make ordinary ribbons ebb and widen against the land rather
/// than keeping the constant-width extrusion of a hose. Endpoints stay fixed
/// so connected channels still meet exactly. The field is shared by the
/// water and its gravel bed; engineered spillways and falls keep their exact
/// surveyed width.
fn bank_row(row: [[f64; 3]; 2], t: f64) -> [[f64; 3]; 2] {
    let centre = [
        (row[0][0] + row[1][0]) * 0.5,
        (row[0][1] + row[1][1]) * 0.5,
        (row[0][2] + row[1][2]) * 0.5,
    ];
    let envelope = (std::f64::consts::PI * t).sin().powi(2);
    let scale = (1. + 0.2 * wobble(centre[0], centre[2]) * envelope).clamp(0.72, 1.28);
    row.map(|edge| {
        [
            centre[0] + (edge[0] - centre[0]) * scale,
            edge[1],
            centre[2] + (edge[2] - centre[2]) * scale,
        ]
    })
}

/// Use the same row for the water ribbon and the terrain clearance beneath it.
pub(crate) fn spillway_row(bed: &Spillway, t: f64, height: f64) -> [[f64; 3]; 2] {
    let (dx, dz) = (bed.b.0 - bed.a.0, bed.b.1 - bed.a.1);
    let side = 3.5 / dx.hypot(dz);
    [-side, side].map(|offset| {
        [
            bed.a.0 + dx * t - dz * offset,
            height + 0.35,
            bed.a.1 + dz * t + dx * offset,
        ]
    })
}

/// Ribbon vertices and triangles being gathered for one mesh.
#[derive(Default)]
struct Strip {
    pos: Vec<[f32; 3]>,
    idx: Vec<u32>,
    ends: BTreeMap<(i32, i32), Vec<u32>>,
}

impl Strip {
    /// Lay the channel `a` to `b` as a ribbon `width` wide, `lift` above
    /// `ground`, leaving out the part under the sea.
    fn lay(
        &mut self,
        ground: &dyn Fn(f64, f64) -> f64,
        a: (f64, f64),
        b: (f64, f64),
        width: f64,
        lift: f64,
    ) {
        let len = (b.0 - a.0).hypot(b.1 - a.1).max(1.);
        let steps = (len / 8.).ceil() as usize;
        self.lay_rows(
            a,
            b,
            (0..=steps).map(|k| {
                let t = k as f64 / steps as f64;
                (
                    t,
                    crate::falls::row(ground, a, b, width, lift, t, None)
                        .map(|row| bank_row(row, t)),
                )
            }),
        );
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
        for (t, row) in rows {
            let Some(row) = row else {
                previous = None;
                continue;
            };
            let index = self.pos.len() as u32;
            self.pos.extend(row.map(|edge| edge.map(|v| v as f32)));
            if let Some(i) = previous {
                self.idx.extend([i, index, i + 1, i + 1, index, index + 1]);
            }
            previous = Some(index);
            if t == 0. || t == 1. {
                let (x, z) = if t == 0. { a } else { b };
                self.ends
                    .entry((x as i32, z as i32))
                    .or_default()
                    .extend([index, index + 1]);
            }
        }
    }

    /// Cut the horizontal water surface against the same terrain triangles
    /// that form the visible shoreline. Each wet triangle is emitted once.
    fn pond(&mut self, pool: &Pool, ground: &dyn Fn(f64, f64) -> f64) {
        let step = Pool::STEP;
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
                        .push([x as f32, (pool.level + 0.06) as f32, z as f32])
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

    fn mesh(mut self) -> Option<Mesh> {
        // Adjacent ribbons can share a centreline point while their banks
        // end at different angles. Close the join with their actual edges.
        for ((x, z), mut edges) in self.ends {
            if edges.len() < 4 {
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
        let normals = vec![[0., 1., 0.]; self.pos.len()];
        Some(
            Mesh::new(
                PrimitiveTopology::TriangleList,
                RenderAssetUsages::default(),
            )
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
            .with_inserted_indices(Indices::U32(self.idx)),
        )
    }
}

/// Water width of a channel gathering `cells` drainage cells (metres).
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
    let (mut water, mut bed) = (Strip::default(), Strip::default());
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
    for ((x, y), (u, w), cells) in feed.view.drainage.channels() {
        if cells < MIN_CELLS {
            continue;
        }
        if let Some(spillway) = feed.view.drainage.spillway((x, y)) {
            water.lay_rows(
                spillway.a,
                spillway.b,
                spillway
                    .samples()
                    .map(|(t, h)| (t, Some(spillway_row(spillway, t, h)))),
            );
            continue;
        }
        // Only the land part: skip channels that start and end in the sea.
        if surface(x, y) < 1. && surface(u, w) < 1. {
            continue;
        }
        let width = width(cells);
        if burn.carries(x, y) {
            let width = width + BROAD_WATER;
            bed.lay(&resting, (x, y), (u, w), width + BROAD_BED, 0.3);
            water.lay(&resting, (x, y), (u, w), width, 0.6);
        } else if let Some(reach) = plan.iter().find(|r| r.a == (x, y)) {
            water.lay_reach(&resting, reach, crate::falls::LIFT);
        } else {
            water.lay(&resting, (x, y), (u, w), width, 0.55);
        }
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
    if let Some(mesh) = bed.mesh() {
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: crate::scene::color(crate::style::STREAM_BED),
                perceptual_roughness: 1.,
                double_sided: true,
                cull_mode: None,
                ..default()
            })),
            Transform::default(),
            NotShadowCaster,
        ));
    }
    let Some(mesh) = water.mesh() else {
        return;
    };
    commands.spawn((
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: crate::style::raw(crate::style::FRESH_WATER).with_alpha(0.92),
            perceptual_roughness: 0.12,
            reflectance: 0.6,
            alpha_mode: AlphaMode::Blend,
            double_sided: true,
            cull_mode: None,
            ..default()
        })),
        Transform::default(),
        NotShadowCaster,
        NotShadowReceiver,
    ));
}

#[cfg(test)]
mod crossing_survey {
    use super::*;

    #[test]
    fn ordinary_streams_meander_without_moving_their_junctions() {
        let a = (0., 0.);
        let b = (40., 0.);
        assert_eq!(course(a, b, 0.), a);
        let end = course(a, b, 1.);
        assert!((end.0 - b.0).hypot(end.1 - b.1) < 1e-9);
        let bend = course(a, b, 0.25);
        assert!(bend.1.abs() > 0.1, "short channel stayed ruler-straight");

        let row = [[100., 3., -40.], [100., 3., -42.]];
        let start = bank_row(row, 0.);
        let mid = bank_row(row, 0.3);
        let end = bank_row(row, 1.);
        let width = |r: [[f64; 3]; 2]| (r[0][0] - r[1][0]).hypot(r[0][2] - r[1][2]);
        assert!((width(start) - 2.).abs() < 1e-12);
        assert!((width(end) - 2.).abs() < 1e-12);
        assert!((0.72..=1.28).contains(&(width(mid) / 2.)));
        assert!((width(mid) - 2.).abs() > 0.001);
    }

    #[test]
    fn seed_42_cold_spring_to_lantern_bay() {
        let sim = sim_core::Sim::new(42, sim_core::ISLAND);
        let ground = crate::terrain::Surface::new(42, &sim.state().data, sim.drainage());
        let low = DVec2::new(12_500., -2_000.);
        let high = DVec2::new(21_500., 2_000.);
        let point = |(x, z)| DVec2::new(x, z);
        let mut intersections = 0;
        for route in &sim.roads().routes {
            let line = crate::terrain::regional_centerline(&route.points);
            for ((x, z), end, cells) in sim.drainage().channels() {
                if cells < MIN_CELLS {
                    continue;
                }
                let start = (x, z);
                let a = point(start);
                let b = point(end);
                if a.max(b).cmplt(low).any() || a.min(b).cmpgt(high).any() {
                    continue;
                }
                let spillway = sim.drainage().spillway(start);
                let steps = (a.distance(b) / 8.).ceil() as usize;
                let rows: Vec<_> = if let Some(spillway) = spillway {
                    spillway.samples().map(|(t, _)| a.lerp(b, t)).collect()
                } else {
                    (0..=steps)
                        .map(|k| point(course(start, end, k as f64 / steps as f64)))
                        .collect()
                };
                for reach in rows.windows(2) {
                    let [a, b] = [reach[0], reach[1]];
                    let stream = b - a;
                    for segment in line.windows(2) {
                        let [p, q] = [segment[0], segment[1]].map(|[x, z, _]| DVec2::new(x, z));
                        let road = q - p;
                        let det = road.perp_dot(stream);
                        if det.abs() < 1e-8 {
                            continue;
                        }
                        let t = (a - p).perp_dot(stream) / det;
                        let u = (a - p).perp_dot(road) / det;
                        if !(0. ..1.).contains(&t) || !(0. ..1.).contains(&u) {
                            continue;
                        }
                        let hit = p + t * road;
                        if crate::terrain::surface(&ground, hit.x, hit.y) < 0.2 {
                            continue;
                        }
                        intersections += 1;
                        eprintln!(
                            "{:?} {} → {} at ({:.1}, {:.1}), reach {:?} → {:?}, {} cells, nominal water width {:.1} m",
                            route.class,
                            route.from,
                            route.to,
                            hit.x,
                            hit.y,
                            start,
                            end,
                            cells,
                            if spillway.is_some() { 7. } else { width(cells) },
                        );
                    }
                }
            }
        }
        assert!(
            intersections > 0,
            "the seed-42 corridor should contain a road/stream intersection"
        );
    }
}
