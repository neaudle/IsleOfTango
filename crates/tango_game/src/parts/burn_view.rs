// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Running water. Each burn is a ribbon laid at the level the game says
//! its water stands at, from bank to bank, so what shows over the stones
//! is exactly what pushes on the rover. Streaks of white run down it at
//! the speed of the current; in spate it comes up, widens, runs faster
//! and goes the colour of peat.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::NotShadowCaster;
use bevy::math::Affine2;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use tango_core::glam::Vec3Swizzles;
use tango_core::world::World;

/// Metres of burn one copy of the streaks covers.
const TILE: f32 = 7.0;

#[derive(Component)]
pub struct BurnView {
    burn: usize,
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    /// The spate the ribbon was last laid for.
    laid: f32,
    /// How far the streaks have run, in tiles.
    run: f32,
}

fn hash(x: i32, y: i32) -> f32 {
    let mut n = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263);
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 0xffff) as f32 / 65535.0
}

/// Smooth noise that repeats every `px` by `py` cells.
pub fn tiled(x: f32, y: f32, px: i32, py: i32) -> f32 {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - ix as f32, y - iy as f32);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let at = |i: i32, j: i32| hash(i.rem_euclid(px), j.rem_euclid(py));
    let top = at(ix, iy) + (at(ix + 1, iy) - at(ix, iy)) * sx;
    let bottom = at(ix, iy + 1) + (at(ix + 1, iy + 1) - at(ix, iy + 1)) * sx;
    top + (bottom - top) * sy
}

/// Clear brown-green water with broken white drawn out along the current.
pub fn streaks() -> Image {
    let (w, h) = (64usize, 256usize);
    let mut data = Vec::with_capacity(w * h * 4);
    for j in 0..h {
        for i in 0..w {
            let (u, v) = (i as f32 / w as f32, j as f32 / h as f32);
            // Long in the direction of flow, narrow across it.
            let long = tiled(u * 16.0, v * 3.0, 16, 3);
            let fine = tiled(u * 30.0, v * 8.0, 30, 8);
            let chop = tiled(u * 10.0, v * 18.0, 10, 18);
            let foam = ((long * 0.6 + fine * 0.3 + chop * 0.25) - 0.66).max(0.0) * 3.0;
            let foam = foam.min(1.0) * 0.6;
            // Thinner at the edges, where it runs over the stones of the bank.
            let edge = (1.0 - (u * 2.0 - 1.0).abs()).min(0.25) * 4.0;
            let glint = 0.06 * fine;
            let c = [0.16 + glint + 0.78 * foam, 0.27 + glint + 0.68 * foam, 0.27 + glint + 0.68 * foam];
            let alpha = (0.42 + 0.5 * foam) * (0.45 + 0.55 * edge);
            data.extend(c.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8));
            data.push((alpha * 255.0) as u8);
        }
    }
    let mut image = Image::new(Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}

/// The ribbon for one burn as it is running now: three vertices to every
/// point down its bed, level across from bank to bank.
fn ribbon(world: &World, b: usize) -> Mesh {
    let burn = &world.burns[b];
    let n = burn.pts.len();
    let mut positions = Vec::with_capacity(n * 3);
    let mut uvs = Vec::with_capacity(n * 3);
    let mut indices = Vec::with_capacity(n * 12);
    let mut along = 0.0;
    let mut rows = 0u32;
    for i in 0..n {
        let p = burn.pts[i];
        let (level, half) = world.burn_water(b, i);
        if i > 0 {
            along += p.xz().distance(burn.pts[i - 1].xz());
        }
        let dir = (burn.pts[(i + 1).min(n - 1)] - burn.pts[i.saturating_sub(1)]).xz().normalize_or_zero();
        let side = Vec2::new(-dir.y, dir.x);
        // Just proud of the water the wheels feel, so the ford's flat bed
        // does not flicker through it.
        let y = level + 0.004;
        for (k, u) in [(-1.0, 0.0), (0.0, 0.5), (1.0, 1.0)] {
            let q = p.xz() + side * half * k;
            positions.push([q.x, y, q.y]);
            uvs.push([u, along / TILE]);
        }
        if rows > 0 {
            let o = (rows - 1) * 3;
            for k in 0..2 {
                indices.extend([o + k, o + 3 + k, o + 1 + k, o + 1 + k, o + 3 + k, o + 4 + k]);
            }
        }
        rows += 1;
        // The sea takes it from here.
        if level < 0.0 {
            break;
        }
    }
    let normals = vec![[0.0, 1.0, 0.0]; positions.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(indices))
}

/// Peat comes down with the rain.
fn tint(spate: f32) -> Color {
    Color::srgb(1.0 - 0.2 * spate, 1.0 - 0.3 * spate, 1.0 - 0.45 * spate)
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, sync.in_set(crate::Stage::Show));
}

fn setup(world: Res<crate::Island>, mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let image = images.add(streaks());
    for (b, burn) in world.0.burns.iter().enumerate() {
        let mesh = meshes.add(ribbon(&world.0, b));
        let material = materials.add(StandardMaterial {
            base_color: tint(burn.spate()),
            base_color_texture: Some(image.clone()),
            perceptual_roughness: 0.18,
            reflectance: 0.5,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            ..default()
        });
        commands.spawn((
            BurnView { burn: b, mesh: mesh.clone(), material: material.clone(), laid: burn.spate(), run: 0.0 },
            Mesh3d(mesh),
            MeshMaterial3d(material),
            Transform::IDENTITY,
            NotShadowCaster,
            NoFrustumCulling,
        ));
    }
}

pub fn sync(time: Res<Time>, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut views: Query<&mut BurnView>) {
    let world = &play.game.world;
    for mut view in &mut views {
        let burn = &world.burns[view.burn];
        let spate = burn.spate();
        if (spate - view.laid).abs() > 0.004 {
            view.laid = spate;
            let _ = meshes.insert(&view.mesh, ribbon(world, view.burn));
        }
        // The streaks go down at the pace of the water near the mouth.
        if !play.paused {
            let speed = 0.4 + 6.5 * burn.depth(0.8);
            view.run = (view.run + speed * time.delta_secs() / TILE).fract();
        }
        if let Some(material) = materials.get_mut(&view.material) {
            material.uv_transform = Affine2::from_translation(Vec2::new(0.0, -view.run));
            material.base_color = tint(spate);
        }
    }
}
