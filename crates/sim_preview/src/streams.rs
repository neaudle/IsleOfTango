//! Streams and ponds drawn from the kernel's drainage: every channel that
//! gathers enough catchment becomes a thin water ribbon laid on the ground
//! (wider downstream), every pool a pond. Presentation only; the ribbons follow
//! the shared `terrain::surface`, wander a little so the 200 m lattice steps do
//! not show, and the colour is the sea's shallow teal.
//!
//! The Kettle Reach burn (`terrain::REACH_BURN`) is drawn broader, on a pale
//! gravel bed, so it can be followed from the fell to the sea at village
//! distance; `terrain::Catchment` shades the valley it runs in.
use crate::Feed;
use bevy::asset::RenderAssetUsages;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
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
        let (dx, dz) = (b.0 - a.0, b.1 - a.1);
        let len = dx.hypot(dz).max(1.);
        let (nx, nz) = (-dz / len, dx / len);
        let steps = (len / 8.).ceil() as usize;
        let base = self.pos.len() as u32;
        let mut count: usize = 0;
        for k in 0..=steps {
            let (cx, cz) = course(a, b, k as f64 / steps as f64);
            if ground(cx, cz) < 0.2 {
                continue;
            }
            for s in [-1., 1.] {
                let (px, pz) = (cx + nx * width * 0.5 * s, cz + nz * width * 0.5 * s);
                let ph = ground(px, pz).max(0.1);
                self.pos.push([px as f32, (ph + lift) as f32, pz as f32]);
            }
            count += 1;
        }
        for k in 0..count.saturating_sub(1) {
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

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
    drawn: Res<crate::terrain::HillsideGround>,
) {
    let g = &feed.ground;
    let surface = |x: f64, z: f64| crate::terrain::surface(g, x, z);
    // The broad stream is wide enough to cross whole terrain triangles, so it
    // rests on whichever is higher: the true surface or the drawn mesh.
    let resting = |x: f64, z: f64| surface(x, z).max(drawn.height(x, z));
    let burn = crate::terrain::Catchment::new(&feed.view.drainage, crate::terrain::REACH_BURN);
    let (mut water, mut bed) = (Strip::default(), Strip::default());
    for ((x, y), (u, w), cells) in feed.view.drainage.channels() {
        if cells < MIN_CELLS {
            continue;
        }
        // Only the land part: skip channels that start and end in the sea.
        if surface(x, y) < 1. && surface(u, w) < 1. {
            continue;
        }
        let width = 1.6 + (cells as f64 / 60.).sqrt().min(6.);
        if burn.carries(x, y) {
            let width = width + BROAD_WATER;
            bed.lay(&resting, (x, y), (u, w), width + BROAD_BED, 0.3);
            water.lay(&resting, (x, y), (u, w), width, 0.6);
        } else {
            water.lay(&surface, (x, y), (u, w), width, 0.55);
        }
    }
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
