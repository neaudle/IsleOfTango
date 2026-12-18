//! The sea: one animated material over the whole region. Depth tint and
//! shoreline foam come from the kernel's `Ground` height under each vertex; the
//! swell, ripples and chop come from the kernel's wind. Presentation only.
use crate::Feed;
use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension, MaterialPlugin};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

/// Sea level just under the datum, as in `terrain::build`.
pub const LEVEL: f32 = -3.2;
const CELL: f64 = 40.;
/// Only quads with land (or shallows) near them get their own vertices; open
/// water uses the slab.
const NEAR: f64 = 400.;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Sea {
    #[uniform(100)]
    pub params: Vec4,
}
impl MaterialExtension for Sea {
    fn fragment_shader() -> ShaderRef {
        "embedded://sim_preview/water.wgsl".into()
    }
}
pub type SeaMaterial = ExtendedMaterial<StandardMaterial, Sea>;

#[derive(Resource)]
pub struct SeaHandle(Handle<SeaMaterial>);

pub struct WaterPlugin;
impl Plugin for WaterPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "water.wgsl");
        app.add_plugins(MaterialPlugin::<SeaMaterial>::default());
    }
}

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<SeaMaterial>>,
    feed: Res<Feed>,
) {
    let handle = materials.add(ExtendedMaterial {
        base: StandardMaterial {
            base_color: Color::WHITE,
            perceptual_roughness: 0.1,
            ..default()
        },
        extension: Sea { params: Vec4::ZERO },
    });
    commands.insert_resource(SeaHandle(handle.clone()));
    let (x0, x1, y0, y1) = (-11000., 31000., -14000., 12000.);
    let (nx, ny) = (
        ((x1 - x0) / CELL) as usize + 1,
        ((y1 - y0) / CELL) as usize + 1,
    );
    // Depth of water at each lattice point, negative on land.
    let depth: Vec<f32> = (0..nx * ny)
        .map(|k| {
            let (i, j) = (k % nx, k / nx);
            -(feed.ground.height(x0 + i as f64 * CELL, y0 + j as f64 * CELL) as f32 + 3.0)
        })
        .collect();
    // Which cells are within reach of shallows: dilate the "shallow" mask.
    let reach = (NEAR / CELL) as isize;
    let shallow: Vec<bool> = depth.iter().map(|d| *d < 60.).collect();
    let mut near = vec![false; (nx - 1) * (ny - 1)];
    for j in 0..ny - 1 {
        for i in 0..nx - 1 {
            if !shallow[j * nx + i] {
                continue;
            }
            for dj in -reach..=reach {
                for di in -reach..=reach {
                    let (a, b) = (i as isize + di, j as isize + dj);
                    if a >= 0 && b >= 0 && (a as usize) < nx - 1 && (b as usize) < ny - 1 {
                        near[b as usize * (nx - 1) + a as usize] = true;
                    }
                }
            }
        }
    }
    let mut remap = vec![u32::MAX; nx * ny];
    let (mut pos, mut col, mut idx) = (vec![], vec![], vec![]);
    let mut vert = |k: usize, pos: &mut Vec<[f32; 3]>, col: &mut Vec<[f32; 4]>| -> u32 {
        if remap[k] == u32::MAX {
            remap[k] = pos.len() as u32;
            let (i, j) = (k % nx, k / nx);
            pos.push([
                (x0 + i as f64 * CELL) as f32,
                LEVEL,
                (y0 + j as f64 * CELL) as f32,
            ]);
            col.push([depth[k], 0., 0., 1.]);
        }
        remap[k]
    };
    for j in 0..ny - 1 {
        for i in 0..nx - 1 {
            if !near[j * (nx - 1) + i] {
                continue;
            }
            let a = j * nx + i;
            // Skip cells wholly on land: terrain covers them.
            if [a, a + 1, a + nx, a + nx + 1].iter().all(|&k| depth[k] < -4.) {
                continue;
            }
            let (va, vb, vc, vd) = (
                vert(a, &mut pos, &mut col),
                vert(a + 1, &mut pos, &mut col),
                vert(a + nx, &mut pos, &mut col),
                vert(a + nx + 1, &mut pos, &mut col),
            );
            idx.extend([va, vc, vb, vb, vc, vd]);
        }
    }
    let n = pos.len();
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; n])
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
    .with_inserted_indices(Indices::U32(idx));
    // The open sea beyond: one big quad, uniformly deep, a hair lower so the
    // detailed mesh wins where they meet.
    let r = 400000.;
    let slab = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(
        Mesh::ATTRIBUTE_POSITION,
        vec![
            [10000. - r, LEVEL - 0.05, -r],
            [10000. + r, LEVEL - 0.05, -r],
            [10000. - r, LEVEL - 0.05, r],
            [10000. + r, LEVEL - 0.05, r],
        ],
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; 4])
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[200., 0., 0., 1.]; 4])
    .with_inserted_indices(Indices::U32(vec![0, 2, 1, 1, 2, 3]));
    for m in [mesh, slab] {
        commands.spawn((
            Mesh3d(meshes.add(m)),
            MeshMaterial3d(handle.clone()),
            Transform::default(),
            NotShadowCaster,
            NotShadowReceiver,
        ));
    }
}

/// Wind and daylight drive the sea's chop and its brightness.
pub fn update(
    feed: Res<Feed>,
    sea: Option<Res<SeaHandle>>,
    mut materials: ResMut<Assets<SeaMaterial>>,
) {
    let Some(sea) = sea else { return };
    let Some(m) = materials.get_mut(&sea.0) else {
        return;
    };
    let wind = feed.view.weather.wind_kmh as f32;
    let chop = (wind / 50.).clamp(0.05, 1.);
    let night = 1. - crate::scene::day_amount(feed.view.minute);
    let p = Vec4::new(chop, 0., 0., night);
    if m.extension.params != p {
        m.extension.params = p;
    }
}
