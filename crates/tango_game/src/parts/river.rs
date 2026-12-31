// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The river (`tango_core/src/world/river.rs`): a ribbon of water down the
//! channel it has cut, at the height a wheel meets it. `river.wgsl` makes it
//! run, as fast as it carries things, and breaks it where it falls. Mist hangs
//! at the foot of the falls, and steam over the hot springs.

use crate::grain::{Air, Grain};
use crate::rest::Settle;
use crate::sky::Paint;
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use tango_core::game::Game;
use tango_core::island::{mantel, simmer, sleeve};
use tango_core::island::spill::{FOOT, WARM};
use tango_core::world::World;
use tango_core::world::river::SPILLS;

const SHADER: Handle<Shader> = bevy::asset::uuid_handle!("2f0c7de4-91b3-4c62-8a5d-6be1f9037a18");

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Rapids {
    #[uniform(99)]
    paint: Paint,
    #[uniform(100)]
    air: Air,
    #[texture(103)]
    #[sampler(104)]
    cloud: Handle<Image>,
    #[texture(105)]
    #[sampler(106)]
    cover: Handle<Image>,
}

impl MaterialExtension for Rapids {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

type Water = ExtendedMaterial<StandardMaterial, Rapids>;

#[derive(Component)]
struct River;

/// A puff of mist or steam: which spot it comes from, and which one of its puffs.
#[derive(Component)]
struct Breath(usize, usize);

/// Somewhere that breathes: how wide, how big a puff gets, how long one
/// lasts, how fast it goes up, and how thick it is.
struct Vent {
    at: Vec2,
    over: f32,
    wide: f32,
    size: f32,
    lasts: f32,
    rises: f32,
    thick: f32,
}

const VENTS: [Vent; 8] = [
    Vent { at: FOOT, over: 0.4, wide: 3.4, size: 3.6, lasts: 4.5, rises: 0.8, thick: 0.26 },
    Vent { at: WARM, over: 0.0, wide: 4.2, size: 2.3, lasts: 7.0, rises: 0.42, thick: 0.17 },
    Vent { at: mantel::LANDS, over: 0.4, wide: 2.8, size: 3.2, lasts: 4.2, rises: 0.8, thick: 0.25 },
    Vent { at: sleeve::STEP, over: 0.4, wide: 2.8, size: 3.2, lasts: 4.2, rises: 0.8, thick: 0.23 },
    Vent { at: sleeve::FALLS, over: 0.4, wide: 3.4, size: 3.6, lasts: 4.5, rises: 0.8, thick: 0.26 },
    // Where the water of the Simmer comes out, the bath, and wherever it falls.
    Vent { at: simmer::EYE, over: 0.35, wide: 0.3, size: 0.9, lasts: 4.0, rises: 0.5, thick: 0.2 },
    Vent { at: simmer::BATH, over: 0.4, wide: 1.1, size: 1.25, lasts: 6.0, rises: 0.42, thick: 0.17 },
    Vent { at: simmer::BATH, over: 0.1, wide: 0.25, size: 0.6, lasts: 2.5, rises: 0.45, thick: 0.16 },
];
/// The first of the last three, which are not on a stream.
const BATHS: usize = VENTS.len() - 3;
const PUFFS: usize = 18;
const SHADES: usize = 8;
/// Further off than this nobody can make it out, m.
const FAR: f32 = 1200.0;

#[derive(Resource, Default)]
struct Breaths {
    clock: f32,
    shades: Vec<Handle<StandardMaterial>>,
}

pub fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Water>::default()).init_resource::<Breaths>();
    let _ = app.world_mut().resource_mut::<Assets<Shader>>().insert(SHADER.id(), Shader::from_wgsl(include_str!("river.wgsl"), "river.wgsl"));
    app.add_systems(Startup, setup).add_systems(Update, (sync, breathe).in_set(crate::Stage::Surroundings).after(crate::sky::paint));
}

/// Points across the ribbon, from bank to bank.
const ACROSS: usize = 9;

/// The top of the water when nothing has made it rise. Each point says where
/// on the river it is: metres off the middle and seconds from the spring,
/// so that a pattern carried along by the second goes as fast as the water;
/// how white it is there and how steep; how deep, how near the edge, and
/// last how much of it is not yet the sea.
fn ribbon(world: &World) -> Mesh {
    let river = &world.river;
    let (mut at, mut up, mut place, mut run, mut depth, mut order) = (vec![], vec![], vec![], vec![], vec![], vec![]);
    let (mut since, mut white) = (0.0f32, 1.0f32);
    let tops: Vec<usize> = river.streams().map(|s| s.start).collect();
    for (i, r) in river.reaches.iter().enumerate() {
        // It takes a while to settle after it has been broken up.
        white = (white * 0.78).max(((r.fall - 0.14) / 0.45).clamp(0.0, 1.0));
        since += 2.0 / r.speed.max(0.4);
        let ahead = Vec2::new(river.across[i].x, river.across[i].y);
        let side = ahead.perp();
        let n = Vec3::new(ahead.x * r.fall, 1.0, ahead.y * r.fall).normalize();
        for k in 0..ACROSS {
            let off = (k as f32 / (ACROSS - 1) as f32 * 2.0 - 1.0) * (r.half + SPILLS);
            at.push([r.at.x + side.x * off, r.at.y, r.at.z + side.y * off]);
            up.push(n.to_array());
            place.push([off, since]);
            run.push([white, r.fall]);
            depth.push([r.deep, off.abs() / r.half, 0.0, ((r.at.y + 1.6) / 1.6).clamp(0.0, 1.0)]);
        }
        if !tops.contains(&i) {
            let row = (i * ACROSS) as u32;
            for k in row..row + ACROSS as u32 - 1 {
                let above = k - ACROSS as u32;
                order.extend([above, above + 1, k, above + 1, k + 1, k]);
            }
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, place)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, run)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, depth)
        .with_inserted_indices(Indices::U32(order))
}

fn setup(
    mut commands: Commands,
    world: Res<crate::Island>,
    grain: Res<Grain>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut waters: ResMut<Assets<Water>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut breaths: ResMut<Breaths>,
) {
    if world.0.river.reaches.is_empty() {
        return;
    }
    let water = waters.add(Water {
        base: StandardMaterial { perceptual_roughness: 0.2, reflectance: 0.35, alpha_mode: AlphaMode::Blend, double_sided: true, cull_mode: None, ..default() },
        extension: Rapids { paint: default(), air: default(), cloud: grain.cloud.clone(), cover: grain.cover.clone() },
    });
    commands.spawn((River, Mesh3d(meshes.add(ribbon(&world.0))), MeshMaterial3d(water), Transform::IDENTITY, NotShadowCaster));
    let soft = images.add(crate::hearth_view::wisp());
    breaths.shades = (0..SHADES)
        .map(|n| {
            let alpha = VENTS[0].thick * (n + 1) as f32 / SHADES as f32;
            materials.add(StandardMaterial { base_color: Color::srgba(0.92, 0.95, 0.97, alpha), base_color_texture: Some(soft.clone()), alpha_mode: AlphaMode::Blend, perceptual_roughness: 1.0, reflectance: 0.0, ..default() })
        })
        .collect();
    let sheet = meshes.add(Rectangle::new(2.0, 2.0));
    for v in 0..VENTS.len() {
        for n in 0..PUFFS {
            commands.spawn((Breath(v, n), Mesh3d(sheet.clone()), MeshMaterial3d(breaths.shades[0].clone()), Transform::IDENTITY, Visibility::Hidden, NotShadowCaster));
        }
    }
}

fn sync(play: Res<crate::Play>, paint: Res<Paint>, air: Res<Air>, river: Option<Single<(&mut Transform, &MeshMaterial3d<Water>), With<River>>>, mut waters: ResMut<Assets<Water>>) {
    let Some(mut river) = river else { return };
    river.0.settle(Transform::from_xyz(0.0, play.game.world.risen(), 0.0));
    if let Some(water) = waters.get_mut(&river.1.0) {
        water.extension.paint = *paint;
        // What the sea has for the tide is how far this is up.
        water.extension.air = Air { wind: Vec4::new(air.wind.x, air.wind.y, play.game.world.risen(), 0.0), ..*air };
    }
}

/// Where one of them comes from now, and how much of it there is.
fn source(game: &Game, k: usize) -> (Vec3, f32) {
    let (v, world) = (&VENTS[k], &game.world);
    let on = |at: Vec2, y: f32| Vec3::new(at.x, y + v.over, at.y);
    let flume = simmer::Flume::of(world);
    match k.checked_sub(BATHS) {
        None => (on(v.at, world.water_level(v.at.x, v.at.y)), 1.0),
        Some(0 | 1) => (on(v.at, world.height(v.at.x, v.at.y)), if flume.is_some() { 1.0 } else { 0.0 }),
        Some(_) => match flume {
            Some(f) => (crate::simmer_view::lands(world, &f) + Vec3::Y * v.over, 1.0),
            None => (on(v.at, 0.0), 0.0),
        },
    }
}

fn breathe(
    play: Res<crate::Play>,
    time: Res<Time>,
    mut breaths: ResMut<Breaths>,
    eye: Single<&Transform, (With<crate::MainCam>, Without<Breath>)>,
    mut puffs: Query<(&Breath, &mut Transform, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    if !(play.paused || play.waiting) {
        breaths.clock += play.fixed_dt.unwrap_or(time.delta_secs()).min(0.1);
    }
    let game = &play.game;
    let from: [Option<(Vec3, Vec2, f32)>; VENTS.len()] = std::array::from_fn(|k| {
        let (at, much) = source(game, k);
        (much > 0.0 && at.distance(eye.translation) < FAR).then(|| (at, game.sky_at(VENTS[k].at).wind, much))
    });
    for (Breath(v, n), mut at, mut seen, mut paint) in &mut puffs {
        let vent = &VENTS[*v];
        let Some((foot, wind, much)) = from[*v] else {
            seen.set_if_neq(Visibility::Hidden);
            continue;
        };
        let turn = breaths.clock / vent.lasts + *n as f32 / PUFFS as f32;
        let (age, round) = (turn.fract(), turn.floor() as i32);
        let pick = |salt: u32| game.world.scatter(*n as i32 * 7 + *v as i32, round, 1700 + salt);
        // Out of the wind down here, until it gets up a little way.
        let blown = wind * 0.22 * vent.lasts * age * age;
        let start = Vec2::from_angle(pick(0) * std::f32::consts::TAU) * vent.wide * pick(1).sqrt();
        let to = foot + Vec3::new(start.x + blown.x, vent.rises * vent.lasts * age, start.y + blown.y);
        let thick = vent.thick / VENTS[0].thick * (age * 5.0).min(1.0) * (1.0 - age).powf(1.2) * (0.6 + 0.4 * pick(2)) * much;
        // From inside one it would be a sheet over everything.
        let thick = thick * ((to.distance(eye.translation) / vent.size - 0.6) / 1.2).clamp(0.0, 1.0);
        let shade = (thick * SHADES as f32).round() as usize;
        seen.set_if_neq(if shade > 0 { Visibility::Visible } else { Visibility::Hidden });
        if shade > 0 {
            *at = Transform::from_translation(to).with_rotation(eye.rotation).with_scale(Vec3::splat(vent.size * (0.35 + 0.65 * age.sqrt())));
            let of = &breaths.shades[(shade - 1).min(SHADES - 1)];
            if paint.0 != *of {
                paint.0 = of.clone();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    #[test]
    fn what_is_drawn_is_where_the_water_is() {
        let world = crate::test_island::new_world();
        let mesh = ribbon(&world);
        let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        let Some(VertexAttributeValues::Float32x2(run)) = mesh.attribute(Mesh::ATTRIBUTE_UV_1) else { panic!() };
        // (Down by the sea the sea has it.)
        for p in points.iter().skip(ACROSS / 2).step_by(ACROSS).filter(|p| p[1] > 0.5) {
            assert!((world.water_level(p[0], p[2]) - p[1]).abs() < 0.05, "at {p:?}");
        }
        assert!(run.iter().any(|r| r[0] > 0.95) && run.iter().any(|r| r[0] < 0.2), "white all the way, or nowhere");
    }
}
