// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The sea and the tarns. The water is level as far as anything that floats
//! or drives is concerned; `sea.wgsl` puts the wind on it, lets the bottom
//! show where it is shallow, breaks it on the beaches and draws the white
//! water the ferry leaves. The chart of depths it reads is asked of the same
//! `World` the wheels find the bottom of.

use crate::grain::{Air, Grain};
use crate::rest::Settle;
use crate::sky::Paint;
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::light::NotShadowCaster;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat};
use bevy::shader::ShaderRef;
use tango_core::world::{WORLD_D, WORLD_W, World};

const SHADER: Handle<Shader> = bevy::asset::uuid_handle!("7c1e5b90-3d42-4f8a-a6e7-08d2c49b51f3");

/// Metres between soundings on the chart, and the deepest it can say
/// (`DEEPEST` in `sea.wgsl`).
const STEP: f32 = 8.0;
const DEEPEST: f32 = 30.0;

/// The ferry, for the water it moves.
#[derive(Clone, Copy, Debug, Default, Reflect, ShaderType)]
struct Boat {
    /// Middle x z, and the way it is going.
    at: Vec4,
    /// Half its beam, half its length, how much way is on it 0..1.
    size: Vec4,
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Swell {
    #[uniform(99)]
    paint: Paint,
    #[uniform(100)]
    air: Air,
    #[texture(101)]
    #[sampler(102)]
    chart: Handle<Image>,
    #[texture(103)]
    #[sampler(104)]
    cloud: Handle<Image>,
    #[texture(105)]
    #[sampler(106)]
    cover: Handle<Image>,
    #[uniform(107)]
    boat: Boat,
}

impl MaterialExtension for Swell {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

type Water = ExtendedMaterial<StandardMaterial, Swell>;

/// The sea, which stands wherever the tide has it.
#[derive(Component)]
struct Sea;

pub fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Water>::default());
    let _ = app.world_mut().resource_mut::<Assets<Shader>>().insert(SHADER.id(), Shader::from_wgsl(include_str!("sea.wgsl"), "sea.wgsl"));
    app.add_systems(Startup, setup).add_systems(Update, sync.in_set(crate::Stage::Surroundings).after(crate::sky::paint));
}

/// How deep the water lies all over the map at high water, as a picture.
/// The square root of it, so that the shallows are the well drawn part.
fn chart(world: &World) -> Image {
    let (w, d) = ((WORLD_W / STEP) as usize, (WORLD_D / STEP) as usize);
    let mut data = vec![0u8; w * d];
    let rows = d.div_ceil(16);
    std::thread::scope(|s| {
        for (band, part) in data.chunks_mut(rows * w).enumerate() {
            s.spawn(move || {
                for (k, v) in part.iter_mut().enumerate() {
                    let (x, z) = (((k % w) as f32 + 0.5) * STEP, ((k / w + band * rows) as f32 + 0.5) * STEP);
                    *v = sounding(world.high_water(x, z) - world.land_height(x, z));
                }
            });
        }
    });
    let size = Extent3d { width: w as u32, height: d as u32, depth_or_array_layers: 1 };
    let mut image = Image::new(size, TextureDimension::D2, data, TextureFormat::R8Unorm, RenderAssetUsages::RENDER_WORLD);
    image.sampler = ImageSampler::linear();
    image
}

fn sounding(depth: f32) -> u8 {
    ((depth / DEEPEST).clamp(0.0, 1.0).sqrt() * 255.0).round() as u8
}

fn setup(mut commands: Commands, world: Res<crate::Island>, grain: Res<Grain>, mut meshes: ResMut<Assets<Mesh>>, mut images: ResMut<Assets<Image>>, mut waters: ResMut<Assets<Water>>) {
    let water = waters.add(Water {
        base: StandardMaterial { perceptual_roughness: 0.2, reflectance: 0.35, alpha_mode: AlphaMode::Blend, ..default() },
        extension: Swell { paint: default(), air: default(), chart: images.add(chart(&world.0)), cloud: grain.cloud.clone(), cover: grain.cover.clone(), boat: default() },
    });
    commands.spawn((
        Sea,
        Mesh3d(meshes.add(Plane3d::default().mesh().size(60000.0, 60000.0))),
        MeshMaterial3d(water.clone()),
        Transform::from_xyz(WORLD_W / 2.0, 0.0, WORLD_D / 2.0),
        NotShadowCaster,
    ));
    for lake in &world.0.lakes {
        commands.spawn((
            Mesh3d(meshes.add(Circle::new(lake.radius))),
            MeshMaterial3d(water.clone()),
            Transform::from_xyz(lake.centre.x, lake.level, lake.centre.y).with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
            NotShadowCaster,
        ));
    }
}

fn sync(play: Res<crate::Play>, world: Res<crate::Island>, paint: Res<Paint>, air: Res<Air>, mut sea: Single<(&mut Transform, &MeshMaterial3d<Water>), With<Sea>>, mut waters: ResMut<Assets<Water>>) {
    let to = Transform { translation: Vec3 { y: play.game.world.tide(), ..sea.0.translation }, ..*sea.0 };
    sea.0.settle(to);
    let Some(water) = waters.get_mut(&sea.1.0) else { return };
    water.extension.air = *air;
    water.extension.paint = *paint;
    if let Some(deck) = &world.0.deck {
        let ferry = play.game.ferry;
        let c = deck.centre() + ferry.velocity(deck) * play.game.lead();
        let way = deck.axis() * if ferry.eastbound { 1.0 } else { -1.0 };
        water.extension.boat = Boat { at: Vec4::new(c.x, c.y, way.x, way.y), size: Vec4::new(deck.half.x + 0.17, deck.half.y, ferry.way, 0.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chart_is_finest_where_the_bottom_shows_and_dry_land_is_nought() {
        assert_eq!(sounding(-3.0), 0);
        assert_eq!(sounding(400.0), 255);
        let read = |v: u8| (v as f32 / 255.0).powi(2) * DEEPEST;
        for depth in [0.2f32, 0.5, 1.0, 2.0] {
            assert!((read(sounding(depth)) - depth).abs() < 0.04, "{depth} reads {}", read(sounding(depth)));
        }
    }
}
