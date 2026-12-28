// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The weather as it looks from the ground. The cloud overhead is the same
//! field the game's rain comes out of, so a dark bank on the horizon is a
//! shower on its way, and the streaks fall only where the road is getting
//! wet.

use crate::rest::{Settle, unseen};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use tango_core::noise::{rand01, smoothstep};
use tango_core::weather::{DRIFT, Sky};

/// The sky over the camera, eased so that nothing snaps.
#[derive(Resource)]
pub struct Seen(pub Sky);

/// One heap of cloud: which corner of the lattice it fills, counted from
/// the cell under the camera.
#[derive(Component)]
pub struct Heap {
    slot: IVec2,
    shade: usize,
}

#[derive(Component)]
pub struct Streak(u32);

#[derive(Component)]
pub struct Lid;

#[derive(Resource)]
pub struct Paints {
    /// Fair-weather white, a grey deck, a rain cloud.
    heaps: [Handle<StandardMaterial>; 3],
    rain: Handle<StandardMaterial>,
}

/// Metres between heaps, and how many each way from the camera.
const CELL: f32 = 1050.0;
const REACH: i32 = 9;
const STREAKS: u32 = 900;

/// Several balls run together with a flat base, shaded by height: the
/// material is unlit, so the modelling is painted on.
fn heap_mesh(variant: u32) -> Mesh {
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
    let (mut positions, mut colours, mut indices): (Vec<[f32; 3]>, Vec<[f32; 4]>, Vec<u32>) = default();
    let ball = Sphere::new(1.0).mesh().ico(2).unwrap();
    let Some(VertexAttributeValues::Float32x3(points)) = ball.attribute(Mesh::ATTRIBUTE_POSITION) else { unreachable!() };
    let Some(Indices::U32(faces)) = ball.indices() else { unreachable!() };
    for k in 0..6 {
        let r = |salt: i32| rand01(k, salt, 7000 + variant);
        let size = 0.34 + 0.3 * r(1);
        let centre = Vec3::new((r(2) - 0.5) * 1.5, 0.0, (r(3) - 0.5) * 0.9);
        // The middle of the heap stands tallest.
        let tall = size * (1.25 - centre.x.abs() * 0.7);
        let base = positions.len() as u32;
        for p in points {
            let up = p[1].max(-0.22);
            let at = centre + Vec3::new(p[0] * size, up * tall, p[2] * size);
            let lit = smoothstep(-0.1, 0.55, at.y);
            positions.push(at.to_array());
            colours.push([0.5 + 0.5 * lit, 0.54 + 0.46 * lit, 0.62 + 0.38 * lit, 1.0]);
        }
        indices.extend(faces.iter().map(|i| base + i));
    }
    let normals = vec![[0.0, 1.0, 0.0]; positions.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
        .with_inserted_indices(Indices::U32(indices))
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, sync.in_set(crate::Stage::Surroundings));
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mut paint = || materials.add(StandardMaterial { base_color: Color::WHITE, unlit: true, fog_enabled: false, ..default() });
    let heaps = [paint(), paint(), paint()];
    let shapes: Vec<Handle<Mesh>> = (0..5).map(|v| meshes.add(heap_mesh(v))).collect();
    for a in -REACH..=REACH {
        for b in -REACH..=REACH {
            commands.spawn((
                Heap { slot: IVec2::new(a, b), shade: 0 },
                Mesh3d(shapes[(a * 7 + b * 13).rem_euclid(5) as usize].clone()),
                MeshMaterial3d(heaps[0].clone()),
                Transform::from_scale(Vec3::ZERO),
                Visibility::Hidden,
                NotShadowCaster,
            ));
        }
    }
    // A grey lid inside the blue dome: it closes over as the cloud or the
    // fog thickens, behind the heaps and in front of the sky.
    let lid = materials.add(StandardMaterial { base_color: Color::NONE, unlit: true, alpha_mode: AlphaMode::Blend, cull_mode: None, fog_enabled: false, ..default() });
    commands.spawn((Lid, Mesh3d(meshes.add(Sphere::new(1.0).mesh().uv(32, 16))), MeshMaterial3d(lid), Transform::from_scale(Vec3::splat(10700.0)), NotShadowCaster));
    let rain = materials.add(StandardMaterial {
        base_color: Color::srgba(0.82, 0.87, 0.92, 0.3),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        fog_enabled: false,
        ..default()
    });
    let streak = meshes.add(Cuboid::new(0.012, 1.0, 0.012));
    for i in 0..STREAKS {
        commands.spawn((Streak(i), Mesh3d(streak.clone()), MeshMaterial3d(rain.clone()), Transform::default(), Visibility::Hidden, NotShadowCaster));
    }
    commands.insert_resource(Paints { heaps, rain });
    commands.insert_resource(Seen(Sky::FAIR));
}

pub fn sync(
    time: Res<Time>,
    play: Res<crate::Play>,
    mut seen: ResMut<Seen>,
    paints: Res<Paints>,
    cam: Single<(&Transform, &Projection), (With<crate::MainCam>, Without<Heap>, Without<Streak>)>,
    mut heaps: Query<(&mut Heap, &mut Transform, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>), Without<Streak>>,
    mut streaks: Query<(&Streak, &mut Transform, &mut Visibility), Without<Heap>>,
    mut lid: Single<(&mut Transform, &MeshMaterial3d<StandardMaterial>), (With<Lid>, Without<Heap>, Without<Streak>, Without<crate::MainCam>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut started: Local<bool>,
) {
    let game = &play.game;
    let (cam, lens) = *cam;
    let eye = cam.translation;
    let now = game.weather.at(game.clock, eye.xz(), game.world.height(eye.x, eye.z).max(0.0));
    // A still picture and the first frame take the sky as it is.
    let ease = if *started && play.fixed_dt.is_none() { (time.delta_secs() * 0.8).min(1.0) } else { 1.0 };
    *started = true;
    let s = &mut seen.0;
    s.cover += (now.cover - s.cover) * ease;
    s.rain += (now.rain - s.rain) * ease;
    s.fog += (now.fog - s.fog) * ease;
    s.wet += (now.wet - s.wet) * ease;
    s.wind += (now.wind - s.wind) * ease;
    let sky = seen.0;

    // Heaps of cloud ride the same drift the weather does.
    let d = crate::scene::daylight(game.minute_of_day());
    let day = d.strength;
    let murk = sky.fog.max(sky.rain * 0.5);
    let haze = crate::scene::haze(&d, &sky);
    let tint = |grey: f32, warm: f32| {
        let lit = crate::scene::blend(d.horizon, [1.0, 0.98, 0.97], day);
        let c = crate::scene::blend([lit[0] * grey, lit[1] * grey, lit[2] * (grey + 0.03)], d.sun_colour, warm * (1.0 - day).min(0.5));
        crate::scene::blend(c, haze, murk)
    };
    for (paint, colour) in paints.heaps.iter().zip([tint(1.0, 0.5), tint(0.74, 0.25), tint(0.5, 0.0)]) {
        if let Some(m) = materials.get_mut(paint) {
            m.base_color = Color::srgb(colour[0], colour[1], colour[2]);
        }
    }
    lid.0.translation = eye;
    if let Some(m) = materials.get_mut(&lid.1.0) {
        let over = smoothstep(0.5, 0.95, sky.cover).max(sky.fog);
        m.base_color = Color::srgba(haze[0], haze[1], haze[2], over);
    }
    let drift = DRIFT.as_dvec2() * game.clock;
    let adrift = eye.xz().as_dvec2() - drift;
    let home = (adrift / CELL as f64).floor();
    let hidden = sky.fog > 0.7;
    for (mut heap, mut at, mut visible, mut paint) in &mut heaps {
        let cell = home + heap.slot.as_dvec2();
        let (ix, iz) = ((cell.x as i64).rem_euclid(1 << 20) as i32, (cell.y as i64).rem_euclid(1 << 20) as i32);
        let r = |salt: u32| rand01(ix, iz, 4100 + salt);
        let ground = ((cell + bevy::math::DVec2::new(r(1) as f64, r(2) as f64)) * CELL as f64 + drift).as_vec2();
        let cover = game.weather.cover(game.clock, ground);
        // Scattered heaps in fair weather, shoulder to shoulder under a front.
        let grown = smoothstep(0.1, 0.72, cover + (r(3) - 0.5) * 0.34);
        // Fade out at the edge of the lattice rather than pop.
        let edge = 1.0 - smoothstep(0.78, 1.0, ground.distance(eye.xz()) / (REACH as f32 * CELL));
        let size = grown * edge * CELL * (0.75 + 0.5 * r(4)) * (1.0 + 0.5 * smoothstep(0.6, 1.0, cover));
        if size < 40.0 || hidden {
            visible.set_if_neq(Visibility::Hidden);
            continue;
        }
        visible.set_if_neq(Visibility::Inherited);
        let base = 760.0 + 420.0 * r(5) - 330.0 * smoothstep(0.6, 1.0, cover);
        // A heap drifts and swells in steps too small to see from the ground.
        let to = Transform { translation: Vec3::new(ground.x, base, ground.y), rotation: Quat::from_rotation_y(r(6) * 6.28), scale: Vec3::new(size, size * (0.5 + 0.25 * r(7)), size) };
        at.settle_within(to, if play.shot.is_none() { unseen(cam, lens, to.translation) } else { 0.0 });
        let shade = if cover > 0.8 { 2 } else if cover > 0.56 { 1 } else { 0 };
        if heap.shade != shade {
            heap.shade = shade;
            paint.0 = paints.heaps[shade].clone();
        }
    }

    // Rain, in a box that travels with the camera.
    if let Some(m) = materials.get_mut(&paints.rain) {
        let light = 0.35 + 0.6 * day;
        m.base_color = Color::srgba(0.82 * light, 0.87 * light, 0.92 * light, 0.16 + 0.2 * sky.rain);
    }
    let fall = Vec3::new(sky.wind.x * 0.55, -10.5, sky.wind.y * 0.55);
    let lean = Quat::from_rotation_arc(Vec3::NEG_Y, fall.normalize());
    let t = (game.clock / 30.0).rem_euclid(3600.0) as f32;
    let shown = (smoothstep(0.0, 0.9, sky.rain) * STREAKS as f32) as u32;
    let size = Vec3::new(26.0, 15.0, 26.0);
    for (streak, mut at, mut visible) in &mut streaks {
        if streak.0 >= shown {
            visible.set_if_neq(Visibility::Hidden);
            continue;
        }
        visible.set_if_neq(Visibility::Inherited);
        let r = |salt: i32| rand01(streak.0 as i32, salt, 9100);
        let start = Vec3::new(r(1), r(2), r(3)) * size;
        let quick = 0.85 + 0.3 * r(4);
        let p = start + fall * quick * t - eye;
        let wrapped = Vec3::new(p.x.rem_euclid(size.x), p.y.rem_euclid(size.y), p.z.rem_euclid(size.z)) - size * Vec3::new(0.5, 0.4, 0.5);
        at.translation = eye + wrapped;
        at.rotation = lean;
        at.scale = Vec3::new(1.0, 0.4 + 0.4 * r(5), 1.0);
    }
}
