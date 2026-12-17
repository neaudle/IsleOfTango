//! The whole island as one continuous 3D surface: the kernel's regional relief
//! drawn at world scale, blended into each settlement's detailed land plate so
//! the camera can zoom from a room to the entire island without a seam.
//! Presentation only: it reads `sim_core::geography::relief` and never writes.
use crate::scene::{color, land_limits};
use crate::Feed;
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

const X0: f64 = -11000.;
const X1: f64 = 31000.;
const Y0: f64 = -14000.;
const Y1: f64 = 12000.;
const CELL: f64 = 70.;
/// Vertical exaggeration so ridges read from a high oblique camera.
const RISE: f64 = 1.6;
/// Distance over which the regional ground rises from the settlement plate.
const BLEND: f64 = 700.;
const SEA_TOP: f32 = -2.7;

/// Distance from a point to the settlement's land plate (0 inside it).
fn plate_gap(coast: f64, x: f64, z: f64) -> f64 {
    let (px, pz) = (x - coast, z);
    // Distance to the vertical extent first, then to the section's x limits.
    let zc = pz.clamp(-278., 1063.);
    let dz = pz - zc;
    let (l, r) = land_limits(zc as f32).map_or((0., 0.), |(l, r)| (l as f64, r as f64));
    let dx = (l - px).max(px - r).max(0.);
    dx.hypot(dz)
}

fn paint(z: f64, gap: f64) -> [f32; 4] {
    let lin = |c| color(c).to_linear();
    let mix = |a: LinearRgba, b: LinearRgba, t: f64| a.mix(&b, t.clamp(0., 1.) as f32);
    let smooth = |a: f64, b: f64, x: f64| {
        let t = ((x - a) / (b - a)).clamp(0., 1.);
        t * t * (3. - 2. * t)
    };
    let c = if z < 0. {
        // Shallows: pale teal deepening into the open-sea colour.
        mix(lin(0x4f9a99), lin(0x245464), -z / 60.)
    } else {
        let mut c = mix(lin(0xc5b589), lin(0x668c60), smooth(0., 16., z));
        c = mix(c, lin(0x8b9766), smooth(80., 160., z));
        c = mix(c, lin(0x92816d), smooth(320., 440., z));
        c = mix(c, lin(0x8e9094), smooth(650., 760., z));
        c = mix(c, lin(0xdee8ec), smooth(990., 1100., z));
        // Beside a settlement the ground matches its detailed land plate.
        mix(lin(0x728769), c, smooth(0., 500., gap)).mix(&c, 0.0)
    };
    c.to_f32_array()
}

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
) {
    let d = &feed.data;
    let seed = feed.seed;
    let plates: Vec<f64> = d
        .settlements
        .iter()
        .map(|t| t.origin_x + d.shore_x)
        .collect();
    let (nx, ny) = (
        ((X1 - X0) / CELL) as usize + 1,
        ((Y1 - Y0) / CELL) as usize + 1,
    );
    let mut pos = Vec::with_capacity(nx * ny);
    let mut col = Vec::with_capacity(nx * ny);
    for j in 0..ny {
        for i in 0..nx {
            let (x, z) = (X0 + i as f64 * CELL, Y0 + j as f64 * CELL);
            let gap = plates
                .iter()
                .map(|c| plate_gap(*c, x, z))
                .fold(f64::MAX, f64::min);
            let real = sim_core::geography::relief(seed, x, z);
            let y = if real < 0. {
                // Water stays under the sea slab; only the shallows show.
                if real > -60. { SEA_TOP as f64 + 0.15 } else { -4. }
            } else {
                let s = (gap / BLEND).clamp(0., 1.);
                let s = s * s * (3. - 2. * s);
                // Hidden just under the plate, then rising to the real relief.
                -0.6 + (real * RISE + 0.6) * s
            };
            pos.push([x as f32, y as f32, z as f32]);
            col.push(paint(real, gap));
        }
    }
    let mut idx = Vec::with_capacity((nx - 1) * (ny - 1) * 6);
    for j in 0..ny - 1 {
        for i in 0..nx - 1 {
            let a = (j * nx + i) as u32;
            let (b, c, e) = (a + 1, a + nx as u32, a + nx as u32 + 1);
            idx.extend([a, c, b, b, c, e]);
        }
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
    .with_inserted_indices(Indices::U32(idx));
    mesh.compute_smooth_normals();
    commands.spawn((
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.92,
            ..default()
        })),
        Transform::default(),
        NotShadowCaster,
    ));
}
