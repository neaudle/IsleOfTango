//! Streams and ponds drawn from the kernel's drainage: every channel that
//! gathers enough catchment becomes a thin water ribbon laid on the ground
//! (wider downstream), every pool a pond. Presentation only; the ribbons follow
//! the shared `terrain::surface`, wander a little so the 200 m lattice steps do
//! not show, and the colour is the sea's shallow teal.
//!
//! Steep stretches carry waterfalls and stepped cascades (`falls`): those
//! channels are laid in spans that stop at each lip and resume in each pool.
//!
//! The Kettle Reach burn (`terrain::REACH_BURN`) is drawn broader, on a pale
//! gravel bed, so it can be followed from the fell to the sea at village
//! distance; `terrain::Catchment` shades the valley it runs in.
use crate::Feed;
use bevy::asset::RenderAssetUsages;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::math::DVec2;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

/// Drainage cells a channel must gather before it is drawn as a stream.
pub const MIN_CELLS: u32 = 28;
/// Extra water width, and the gravel showing beyond the water on both sides
/// together, of a stream drawn to be followed from afar (metres).
const BROAD_WATER: f64 = 3.5;
const BROAD_BED: f64 = 9.;

fn wobble(x: f64, z: f64) -> f64 {
    ((x * 0.043).sin() + (z * 0.037 + 1.3).sin() + (x * 0.011 + z * 0.017).sin()) * 0.5
}

/// The drawn centreline of the channel from `a` to `b` at `t` in 0..1: it
/// wanders, pinned at the lattice points so channels still join.
pub fn course(a: (f64, f64), b: (f64, f64), t: f64) -> (f64, f64) {
    let (dx, dz) = (b.0 - a.0, b.1 - a.1);
    let len = dx.hypot(dz).max(1.);
    let (nx, nz) = (-dz / len, dx / len);
    let off = wobble(a.0 + dx * t, a.1 + dz * t) * 14. * (std::f64::consts::PI * t).sin();
    (a.0 + dx * t + nx * off, a.1 + dz * t + nz * off)
}

/// Ribbon vertices and triangles being gathered for one mesh.
#[derive(Default)]
struct Strip {
    pos: Vec<[f32; 3]>,
    idx: Vec<u32>,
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
        let rows: Vec<_> = (0..=steps)
            .filter_map(|k| {
                crate::falls::row(ground, a, b, width, lift, k as f64 / steps as f64, None)
            })
            .collect();
        self.join(&rows);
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
            let rows: Vec<_> = span
                .iter()
                .filter_map(|&t| {
                    crate::falls::row(
                        ground,
                        reach.a,
                        reach.b,
                        reach.width,
                        lift,
                        t,
                        reach.shape(t),
                    )
                })
                .collect();
            self.join(&rows);
        }
    }

    /// One continuous run of ribbon through `rows` (left and right edges).
    fn join(&mut self, rows: &[[[f64; 3]; 2]]) {
        let base = self.pos.len() as u32;
        for r in rows {
            for e in r {
                self.pos.push(e.map(|v| v as f32));
            }
        }
        for k in 0..rows.len().saturating_sub(1) {
            let i = base + 2 * k as u32;
            self.idx.extend([i, i + 2, i + 1, i + 1, i + 2, i + 3]);
        }
    }

    fn mesh(self) -> Option<Mesh> {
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
pub fn width(cells: u32) -> f64 {
    1.6 + (cells as f64 / 60.).sqrt().min(6.)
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
    let burn = crate::terrain::Catchment::new(&feed.view.drainage, crate::terrain::REACH_BURN);
    let (mut water, mut bed) = (Strip::default(), Strip::default());
    // Falls and cascades: found on the drawn ground along each channel that
    // is not the broad burn, kept off roads and away from buildings.
    let segments: Vec<crate::falls::Segment> = feed
        .view
        .drainage
        .channels()
        .filter(|&((x, y), (u, w), cells)| {
            cells >= MIN_CELLS && !burn.carries(x, y) && !(surface(x, y) < 1. && surface(u, w) < 1.)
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
    // Ponds: a flat octagon at the pool's ground height.
    for (n, (x, y)) in feed.view.drainage.pools().enumerate() {
        if n % 3 != 0 {
            continue;
        }
        let h = surface(x, y);
        if h < 3. {
            continue;
        }
        let c = water.pos.len() as u32;
        let top = (h + 0.5) as f32;
        water.pos.push([x as f32, top, y as f32]);
        for s in 0..=12 {
            let a = s as f64 / 12. * std::f64::consts::TAU;
            water
                .pos
                .push([(x + a.cos() * 26.) as f32, top, (y + a.sin() * 22.) as f32]);
            if s > 0 {
                water.idx.extend([c, c + s as u32 + 1, c + s as u32]);
            }
        }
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
