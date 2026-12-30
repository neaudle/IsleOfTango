// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Kettle Spring. The water is drawn where the game says there is some: down
//! the runnel as far as it has got, in the pool, and away down the hill once
//! the pool is full of it. A cold pool is dark and clear. A warm one goes the
//! milky blue of what is dissolved in it, and steams enough to be seen from
//! the village.

use crate::burn_view::{streaks, tiled};
use crate::smoke_view::wisp;
use crate::scene::srgb;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::NotShadowCaster;
use bevy::math::Affine2;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::TAU;
use tango_core::glam::Vec3Swizzles;
use tango_core::noise::{mix, rand01, smoothstep};
use tango_core::world::spring::{BED, GAP, RUNS, Spring, edge};

/// Metres of runnel one copy of the streaks covers, and of pool one copy of
/// the cloud in it.
const TILE: f32 = 3.0;
const CLOUD: f32 = 5.0;

/// Where steam comes from.
#[derive(Clone, Copy, PartialEq)]
enum From {
    /// The rock itself is hot, however the pool is.
    Vent,
    /// Lying about on the water.
    Mist,
    /// Going up over the shoulder of the hill, for the village to see.
    Plume,
}

/// How many puffs, how long each lasts, s, how fast it goes up, m/s, how
/// wide it gets, m, and how thick it is.
struct Source {
    puffs: usize,
    lasts: f32,
    rises: f32,
    wide: f32,
    thick: f32,
}

impl From {
    const fn source(self) -> Source {
        match self {
            From::Vent => Source { puffs: 10, lasts: 5.0, rises: 0.8, wide: 1.3, thick: 0.42 },
            From::Mist => Source { puffs: 30, lasts: 7.0, rises: 0.32, wide: 2.2, thick: 0.5 },
            From::Plume => Source { puffs: 44, lasts: 20.0, rises: 1.8, wide: 6.5, thick: 0.9 },
        }
    }
}

#[derive(Component)]
struct Puff {
    from: From,
    k: usize,
    material: Handle<StandardMaterial>,
}

/// How far down the runnel the water below the gap starts and ends, and
/// whether the pool is running over.
type Laid = (f32, f32, bool);

#[derive(Resource)]
struct Water {
    pool: Handle<StandardMaterial>,
    run: Handle<StandardMaterial>,
    mesh: Handle<Mesh>,
    laid: Laid,
    clock: f32,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, (flow, steam).chain().in_set(crate::Stage::Show).run_if(resource_exists::<Water>));
}

fn level_mesh(positions: Vec<[f32; 3]>, uvs: Vec<[f32; 2]>, indices: Vec<u32>) -> Mesh {
    let normals = vec![[0.0, 1.0, 0.0]; positions.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(indices))
}

/// The top of the pool, thinner towards its edge.
fn surface(spring: &Spring) -> Mesh {
    const ROUND: u32 = 48;
    let pool = spring.plan.pool;
    let (mut positions, mut uvs, mut colours, mut indices) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let rings = [(0.0, 1.0), (0.45, 1.0), (0.78, 0.95), (0.93, 0.75), (1.0, 0.25)];
    for (r, thick) in rings {
        for k in 0..ROUND {
            let a = k as f32 / ROUND as f32 * TAU;
            let at = pool + Vec2::from_angle(a) * edge(a) * r;
            positions.push([at.x, spring.level + 0.003, at.y]);
            uvs.push([at.x / CLOUD, at.y / CLOUD]);
            colours.push([1.0, 1.0, 1.0, thick]);
        }
    }
    for ring in 0..rings.len() as u32 - 1 {
        for k in 0..ROUND {
            let (a, b) = (ring * ROUND + k, ring * ROUND + (k + 1) % ROUND);
            indices.extend([a, b, a + ROUND, b, b + ROUND, a + ROUND]);
        }
    }
    level_mesh(positions, uvs, indices).with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
}

/// The runnel and what runs off, as far as there is water in them.
fn runnels(spring: &Spring, (tail, front, over): Laid) -> Mesh {
    let (mut positions, mut uvs, mut indices) = (Vec::new(), Vec::new(), Vec::<u32>::new());
    let mut lay = |pts: &[Vec3], from: f32, to: f32| {
        let (mut along, mut joined) = (0.0, false);
        for i in 0..pts.len() {
            if i > 0 {
                along += pts[i].xz().distance(pts[i - 1].xz());
            }
            if !(from..=to).contains(&along) {
                joined = false;
                continue;
            }
            let dir = (pts[(i + 1).min(pts.len() - 1)] - pts[i.saturating_sub(1)]).xz().normalize_or_zero();
            // Narrow where it starts and where it has only just got to.
            let half = BED * 1.12 * smoothstep(-0.2, 0.7, along - from).min(smoothstep(-0.2, 0.7, to - along));
            for (k, u) in [(-1.0, 0.0), (0.0, 0.5), (1.0, 1.0)] {
                let q = pts[i].xz() + dir.perp() * half * k;
                positions.push([q.x, pts[i].y + RUNS + 0.004, q.y]);
                uvs.push([u, along / TILE]);
            }
            if joined {
                let o = positions.len() as u32 - 6;
                for k in 0..2 {
                    indices.extend([o + k, o + 3 + k, o + 1 + k, o + 1 + k, o + 3 + k, o + 4 + k]);
                }
            }
            joined = true;
        }
    };
    lay(&spring.runnel, 0.0, spring.gap_at() - GAP.y * 0.4);
    if front > tail {
        lay(&spring.runnel, tail, front);
    }
    if over {
        lay(&spring.runoff, 0.0, f32::MAX);
    }
    level_mesh(positions, uvs, indices)
}

/// Flat stones set round the edge, worn pale, with room left for the water.
fn rim(spring: &Spring, height: impl Fn(f32, f32) -> f32) -> Mesh {
    const STONES: i32 = 34;
    let pool = spring.plan.pool;
    let ways = [spring.plan.gap - pool, spring.plan.sink - pool].map(|w| w.normalize());
    let mut all: Option<Mesh> = None;
    for k in 0..STONES {
        let roll = |salt: u32| rand01(k, 7, 9100 + salt);
        let a = (k as f32 + 0.35 * (roll(0) - 0.5)) / STONES as f32 * TAU;
        let out = Vec2::from_angle(a);
        if ways.iter().any(|w| w.dot(out) > 0.975) {
            continue;
        }
        let at = pool + out * (edge(a) + 0.12 + 0.1 * roll(1));
        // Nearly buried: a wheel goes over them without noticing.
        let half = Vec3::new(0.26 + 0.12 * roll(2), 0.1, 0.36 + 0.08 * roll(3));
        let shade = 0.8 + 0.25 * roll(4);
        let stone = Sphere::new(1.0).mesh().ico(2).unwrap();
        let colours = vec![[0.62 * shade, 0.58 * shade, 0.5 * shade, 1.0]; stone.count_vertices()];
        let lie = Transform::from_xyz(at.x, height(at.x, at.y) - 0.045, at.y).with_rotation(Quat::from_rotation_y(-a + 0.4 * (roll(5) - 0.5))).with_scale(half);
        let stone = stone.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours).transformed_by(lie);
        match &mut all {
            Some(mesh) => mesh.merge(&stone).expect("stones to be alike"),
            None => all = Some(stone),
        }
    }
    all.expect("a stone or two")
}

/// Cloud in the water, the same at every edge.
fn cloudy() -> Image {
    const ACROSS: usize = 128;
    let mut data = Vec::with_capacity(ACROSS * ACROSS * 4);
    for n in 0..ACROSS * ACROSS {
        let (u, v) = ((n % ACROSS) as f32 / ACROSS as f32, (n / ACROSS) as f32 / ACROSS as f32);
        let layer = |cells: i32| tiled(u * cells as f32, v * cells as f32, cells, cells);
        let c = 0.55 * layer(5) + 0.3 * layer(13) + 0.15 * layer(29);
        let c = (255.0 * (0.78 + 0.22 * smoothstep(0.25, 0.75, c))) as u8;
        data.extend([c, c, c, 255]);
    }
    let size = Extent3d { width: ACROSS as u32, height: ACROSS as u32, depth_or_array_layers: 1 };
    let mut image = Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}

/// Cold and clear to hot and milky.
fn colour(warmth: f32) -> Color {
    let w = smoothstep(0.1, 0.9, warmth);
    Color::srgba(mix(0.12, 0.50, w), mix(0.25, 0.80, w), mix(0.26, 0.78, w), mix(0.62, 0.86, w))
}

fn setup(mut commands: Commands, world: Res<crate::Island>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let Some(spring) = &world.0.spring else { return };
    let wet = |image: Handle<Image>, rough: f32| StandardMaterial {
        base_color_texture: Some(image),
        perceptual_roughness: rough,
        reflectance: 0.5,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        ..default()
    };
    let pool = materials.add(StandardMaterial { base_color: colour(spring.warmth()), ..wet(images.add(cloudy()), 0.12) });
    let run = materials.add(wet(images.add(streaks()), 0.18));
    let laid = (0.0, 0.0, false);
    let mesh = meshes.add(runnels(spring, laid));
    commands.spawn((Mesh3d(meshes.add(surface(spring))), MeshMaterial3d(pool.clone()), Transform::IDENTITY, NotShadowCaster, NoFrustumCulling));
    commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(run.clone()), Transform::IDENTITY, NotShadowCaster, NoFrustumCulling));
    let stone = materials.add(StandardMaterial { perceptual_roughness: 0.92, reflectance: 0.25, ..default() });
    commands.spawn((Mesh3d(meshes.add(rim(spring, |x, z| world.0.height(x, z)))), MeshMaterial3d(stone), Transform::IDENTITY));
    commands.insert_resource(Water { pool, run, mesh, laid, clock: 0.0 });

    let (sheet, soft) = (meshes.add(Rectangle::new(2.0, 2.0)), images.add(wisp()));
    for from in [From::Vent, From::Mist, From::Plume] {
        for k in 0..from.source().puffs {
            let material = materials.add(StandardMaterial {
                base_color: srgb(0xf4f6f6).with_alpha(0.0),
                base_color_texture: Some(soft.clone()),
                alpha_mode: AlphaMode::Blend,
                perceptual_roughness: 1.0,
                reflectance: 0.0,
                ..default()
            });
            commands.spawn((Puff { from, k, material: material.clone() }, Mesh3d(sheet.clone()), MeshMaterial3d(material), Transform::IDENTITY, Visibility::Hidden, NotShadowCaster));
        }
    }
}

fn flow(play: Res<crate::Play>, time: Res<Time>, mut water: ResMut<Water>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let Some(spring) = &play.game.world.spring else { return };
    let dt = if play.paused || play.waiting { 0.0 } else { play.fixed_dt.unwrap_or(time.delta_secs()).min(0.1) };
    water.clock += dt;
    let (tail, front) = spring.wet();
    let (now, was) = ((tail, front, spring.warmth() > 0.3), water.laid);
    if (now.0 - was.0).abs() > 0.05 || (now.1 - was.1).abs() > 0.05 || now.2 != was.2 {
        water.laid = now;
        let _ = meshes.insert(&water.mesh, runnels(spring, now));
    }
    let t = water.clock;
    if let Some(m) = materials.get_mut(&water.run) {
        m.uv_transform = Affine2::from_translation(Vec2::new(0.0, -(t * 1.1 / TILE).fract()));
    }
    if let Some(m) = materials.get_mut(&water.pool) {
        m.base_color = colour(spring.warmth());
        m.uv_transform = Affine2::from_translation(Vec2::new((t * 0.009).fract(), (t * 0.014).fract()));
    }
}

/// Where a puff has got to `age` of the way through its life, how big it is
/// and how thick, when it starts `off` from its source.
fn puff(from: From, age: f32, wind: Vec2, off: Vec2, turn: f32) -> (Vec3, f32, f32) {
    let s = from.source();
    let t = age * s.lasts;
    let lean = wind * 0.3 * t * (0.2 + 0.8 * age);
    let sway = (turn + t * 0.5).sin() * 0.06 * s.wide * age;
    let rise = s.rises * t * (1.0 - 0.3 * age);
    let thick = s.thick * (age * 6.0).min(1.0) * (1.0 - age).powf(1.3);
    (Vec3::new(off.x + lean.x + sway, rise, off.y + lean.y - sway), s.wide * mix(0.22, 1.0, age.powf(0.8)), thick)
}

fn steam(play: Res<crate::Play>, water: Res<Water>, mut materials: ResMut<Assets<StandardMaterial>>, eye: Single<&Transform, (With<Camera3d>, Without<Puff>)>, mut puffs: Query<(&Puff, &mut Transform, &mut Visibility)>) {
    let game = &play.game;
    let Some(spring) = &game.world.spring else { return };
    let pool = Vec3::new(spring.plan.pool.x, spring.level, spring.plan.pool.y);
    let sky = game.sky_at(spring.plan.pool);
    let heat = smoothstep(0.15, 0.9, spring.warmth());
    for (Puff { from, k, material }, mut at, mut seen) in &mut puffs {
        let s = from.source();
        let life = water.clock / s.lasts + *k as f32 / s.puffs as f32;
        // Somewhere else on the water every time round.
        let roll = |salt: u32| rand01(*k as i32, life.floor() as i32, 9200 + salt);
        let a = roll(0) * TAU;
        let (start, spread, hot) = match from {
            From::Vent => (spring.runnel[0], 0.0, 1.0),
            From::Mist => (pool, 0.9, heat),
            From::Plume => (pool, 0.55, heat),
        };
        let off = Vec2::from_angle(a) * edge(a) * spread * roll(1).sqrt();
        let (by, size, thick) = puff(*from, life.fract(), sky.wind, off, *k as f32 * 2.4);
        let place = start + by + Vec3::Y * 0.12;
        // Whoever is in among it can still see out.
        let near = smoothstep(size * 0.4, size * 0.4 + 5.0, place.distance(eye.translation));
        let alpha = thick * near * hot;
        seen.set_if_neq(if alpha > 0.004 { Visibility::Visible } else { Visibility::Hidden });
        if alpha > 0.004 {
            *at = Transform::from_translation(place).with_rotation(eye.rotation).with_scale(Vec3::splat(size));
            if let Some(m) = materials.get_mut(material) {
                m.base_color.set_alpha(alpha);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plume_clears_the_roofs_and_the_mist_stays_on_the_water() {
        let top = |from| puff(from, 0.7, Vec2::ZERO, Vec2::ZERO, 0.0).0.y;
        assert!(top(From::Plume) > 15.0 && top(From::Mist) < 2.5);
    }

    #[test]
    fn more_water_is_laid_once_it_is_past_the_gap() {
        let game = tango_core::game::Game::new(42);
        let spring = game.world.spring.as_ref().unwrap();
        let points = |laid| runnels(spring, laid).count_vertices();
        assert!(points((spring.gap_at(), 99.0, true)) > points((0.0, 0.0, false)) + 60);
    }
}
