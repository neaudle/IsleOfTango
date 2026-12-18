//! Streams and ponds drawn from the kernel's drainage: every channel that
//! gathers enough catchment becomes a thin water ribbon laid on the ground
//! (wider downstream), every pool a pond. Presentation only; the ribbons follow
//! the shared `terrain::surface`, wander a little so the 200 m lattice steps do
//! not show, and the colour is the sea's shallow teal.
use crate::Feed;
use bevy::asset::RenderAssetUsages;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

fn wobble(x: f64, z: f64) -> f64 {
    ((x * 0.043).sin() + (z * 0.037 + 1.3).sin() + (x * 0.011 + z * 0.017).sin()) as f64 * 0.5
}

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
) {
    let g = &feed.ground;
    let (mut pos, mut nor, mut idx) = (vec![], vec![], vec![]);
    for ((x, y), (u, w), cells) in feed.view.drainage.channels() {
        if cells < 28 {
            continue;
        }
        // Only the land part: skip channels that start or end in the sea.
        let h0 = crate::terrain::surface(g, x, y);
        let h1 = crate::terrain::surface(g, u, w);
        if h0 < 1. && h1 < 1. {
            continue;
        }
        let width = 1.6 + (cells as f64 / 60.).sqrt().min(6.);
        let (dx, dz) = (u - x, w - y);
        let len = dx.hypot(dz).max(1.);
        let (nx, nz) = (-dz / len, dx / len);
        let steps = (len / 8.).ceil() as usize;
        let base = pos.len() as u32;
        let mut count: usize = 0;
        for k in 0..=steps {
            let t = k as f64 / steps as f64;
            // Wander, pinned at the lattice points so channels still join.
            let off = wobble(x + dx * t, y + dz * t) * 14. * (std::f64::consts::PI * t).sin();
            let (cx, cz) = (x + dx * t + nx * off, y + dz * t + nz * off);
            let h = crate::terrain::surface(g, cx, cz);
            if h < 0.2 {
                continue;
            }
            for s in [-1., 1.] {
                let (px, pz) = (cx + nx * width * 0.5 * s, cz + nz * width * 0.5 * s);
                let ph = crate::terrain::surface(g, px, pz).max(0.1);
                pos.push([px as f32, (ph + 0.55) as f32, pz as f32]);
                nor.push([0., 1., 0.]);
            }
            count += 1;
        }
        for k in 0..count.saturating_sub(1) {
            let i = base + 2 * k as u32;
            idx.extend([i, i + 2, i + 1, i + 1, i + 2, i + 3]);
        }
    }
    // Ponds: a flat octagon at the pool's ground height.
    for (n, (x, y)) in feed.view.drainage.pools().enumerate() {
        if n % 3 != 0 {
            continue;
        }
        let h = crate::terrain::surface(g, x, y);
        if h < 3. {
            continue;
        }
        let c = pos.len() as u32;
        let top = (h + 0.5) as f32;
        pos.push([x as f32, top, y as f32]);
        nor.push([0., 1., 0.]);
        for s in 0..=12 {
            let a = s as f64 / 12. * std::f64::consts::TAU;
            pos.push([(x + a.cos() * 26.) as f32, top, (y + a.sin() * 22.) as f32]);
            nor.push([0., 1., 0.]);
            if s > 0 {
                idx.extend([c, c + s as u32 + 1, c + s as u32]);
            }
        }
    }
    if pos.is_empty() {
        return;
    }
    commands.spawn((
        Mesh3d(
            meshes.add(
                Mesh::new(
                    PrimitiveTopology::TriangleList,
                    RenderAssetUsages::default(),
                )
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
                .with_inserted_indices(Indices::U32(idx)),
            ),
        ),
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
