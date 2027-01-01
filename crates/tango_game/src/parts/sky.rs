// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The weather as it looks from the ground. The cloud overhead is the same
//! field the game's rain comes out of, so a dark bank on the horizon is a
//! shower on its way, and the streaks fall only where the road is getting
//! wet. `sky.wgsl` paints it; what is decided here goes to it, and to the
//! land and sea under it, as one `Air`.

use crate::grain::{Air, Grain};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::math::DVec2;
use bevy::mesh::PrimitiveTopology;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use tango_core::noise::{rand01, smoothstep};
use tango_core::weather::{DRIFT, Sky};

const SHADER: Handle<Shader> = bevy::asset::uuid_handle!("a3f0c1d8-60b7-4c4a-8d35-91e2b7f4a6c2");

/// The sky over the camera, eased so that nothing snaps.
#[derive(Resource)]
pub struct Seen(pub Sky);

/// Points along a side of the picture of where the cloud is, how wide it
/// lies on the map, m, and how old it may get, island seconds.
pub const COVER: usize = 64;
const SPAN: f32 = 44_000.0;
const STALE: f64 = 600.0;
/// The cloud pattern comes round again after this many metres (`MASS` in `air.wgsl`).
const AROUND: f64 = 7200.0;
const STREAKS: u32 = 900;
/// Half the height of the sky's triangle at 1 m, enough for 120 degrees on a very wide window.
const WIDE: f32 = 8.0;

/// The colours of the hour, for `sky.wgsl` and the sea that mirrors it.
#[derive(Clone, Copy, Debug, Default, Reflect, ShaderType, Resource)]
pub struct Paint {
    zenith: Vec4,
    horizon: Vec4,
    haze: Vec4,
    glow: Vec4,
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct Heavens {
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
    #[texture(107, dimension = "3d")]
    #[sampler(108)]
    puffs: Handle<Image>,
}

impl MaterialExtension for Heavens {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

type Firmament = ExtendedMaterial<StandardMaterial, Heavens>;

#[derive(Component)]
pub struct Backdrop;

#[derive(Component)]
pub struct Streak(u32);

#[derive(Resource)]
pub struct Rain(Handle<StandardMaterial>);

/// When and where the cloud was last mapped.
#[derive(Default)]
pub struct Mapped {
    clock: f64,
    corner: Vec2,
    forced: Option<Sky>,
    done: bool,
}

pub fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Firmament>::default());
    let _ = app.world_mut().resource_mut::<Assets<Shader>>().insert(SHADER.id(), Shader::from_wgsl(include_str!("sky.wgsl"), "sky.wgsl"));
    app.init_resource::<Paint>().add_systems(Startup, setup).add_systems(Update, (sync, paint, rain).chain().in_set(crate::Stage::Surroundings));
}

fn setup(mut commands: Commands, grain: Res<Grain>, mut meshes: ResMut<Assets<Mesh>>, mut skies: ResMut<Assets<Firmament>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    // One triangle square to the camera, beyond everything there is and wider than any lens.
    let mut sheet = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
    sheet.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[-WIDE, -WIDE, -1.0], [3.0 * WIDE, -WIDE, -1.0], [-WIDE, 3.0 * WIDE, -1.0]]);
    sheet.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; 3]);
    sheet.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 0.0]; 3]);
    let sky = skies.add(Firmament {
        base: StandardMaterial { unlit: true, cull_mode: None, fog_enabled: false, ..default() },
        extension: Heavens { paint: default(), air: default(), cloud: grain.cloud.clone(), cover: grain.cover.clone(), puffs: grain.puffs.clone() },
    });
    commands.spawn((Backdrop, Mesh3d(meshes.add(sheet)), MeshMaterial3d(sky), Transform::from_scale(Vec3::splat(11_000.0)), NotShadowCaster, NoFrustumCulling));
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
    commands.insert_resource(Rain(rain));
    commands.insert_resource(Seen(Sky::FAIR));
}

/// Looks up what the weather is over the camera, and where the cloud lies.
#[allow(clippy::too_many_arguments)]
pub fn sync(
    time: Res<Time>,
    play: Res<crate::Play>,
    grain: Res<Grain>,
    cam: Single<&Transform, With<crate::MainCam>>,
    mut seen: ResMut<Seen>,
    mut air: ResMut<Air>,
    mut images: ResMut<Assets<Image>>,
    mut started: Local<bool>,
    mut mapped: Local<Mapped>,
) {
    let game = &play.game;
    let eye = cam.translation;
    let now = game.weather.at(game.clock, eye.xz(), game.world.height(eye.x, eye.z).max(0.0));
    // A still picture and the first frame take the sky as it is.
    let ease = if *started && play.fixed_dt.is_none() { (time.delta_secs() * if play.hurry.on() { 6.0 } else { 0.8 }).min(1.0) } else { 1.0 };
    *started = true;
    let s = &mut seen.0;
    s.cover += (now.cover - s.cover) * ease;
    s.rain += (now.rain - s.rain) * ease;
    s.fog += (now.fog - s.fog) * ease;
    s.wet += (now.wet - s.wet) * ease;
    s.wind += (now.wind - s.wind) * ease;
    let sky = seen.0;

    // The banks change slowly as they come, so a map of them made a while
    // ago still holds if it is moved along with the drift.
    let since = game.clock - mapped.clock;
    let corner = mapped.corner + (DRIFT.as_dvec2() * since).as_vec2();
    let off = (eye.xz() - corner - SPAN * 0.5).abs().max_element();
    if !mapped.done || !(0.0..STALE).contains(&since) || off > SPAN * 0.1 || mapped.forced != game.weather.forced {
        *mapped = Mapped { clock: game.clock, corner: eye.xz() - SPAN * 0.5, forced: game.weather.forced, done: true };
        let step = SPAN / COVER as f32;
        let picture = (0..COVER * COVER).map(|k| {
            let at = mapped.corner + Vec2::new((k % COVER) as f32 + 0.5, (k / COVER) as f32 + 0.5) * step;
            (game.weather.cover(game.clock, at) * 255.0) as u8
        });
        if let Some(image) = images.get_mut(&grain.cover) {
            image.data = Some(picture.collect());
        }
    }
    let corner = mapped.corner + (DRIFT.as_dvec2() * (game.clock - mapped.clock)).as_vec2();

    let d = crate::scene::daylight(game.minute_of_day());
    let drift = (DRIFT.as_dvec2() * game.clock).rem_euclid(DVec2::splat(AROUND)).as_vec2();
    let blown = if play.paused || play.still.is_some() { 0.0 } else { play.fixed_dt.unwrap_or(time.delta_secs()) };
    air.sun = d.sun_dir.extend(d.strength);
    air.drift = Vec4::new(drift.x, drift.y, (air.drift.z + blown) % 3600.0, smoothstep(0.42, 0.9, sky.cover).max(sky.fog));
    air.cover = Vec4::new(corner.x, corner.y, 1.0 / SPAN, sky.wet);
    air.wind = sky.wind.extend(game.world.tide()).extend(0.0);
}

fn light(c: [f32; 3], w: f32) -> Vec4 {
    let c = Color::srgb(c[0], c[1], c[2]).to_linear();
    Vec4::new(c.red, c.green, c.blue, w)
}

pub fn paint(play: Res<crate::Play>, seen: Res<Seen>, air: Res<Air>, mut paint: ResMut<Paint>, mut backdrop: Single<(&mut Transform, &MeshMaterial3d<Firmament>), (With<Backdrop>, Without<crate::MainCam>)>, cam: Single<&Transform, With<crate::MainCam>>, mut skies: ResMut<Assets<Firmament>>) {
    let sky = seen.0;
    let d = crate::scene::daylight(play.game.minute_of_day());
    (backdrop.0.translation, backdrop.0.rotation) = (cam.translation, cam.rotation);
    *paint = Paint {
        zenith: light(d.sky, 0.0),
        horizon: light(d.horizon, sky.fog),
        haze: light(crate::scene::haze(&d, &sky), sky.rain),
        glow: light(d.sun_colour, d.dusk),
    };
    if let Some(m) = skies.get_mut(&backdrop.1.0) {
        m.extension.air = *air;
        m.extension.paint = *paint;
    }
}

/// Rain, in a box that travels with the camera.
fn rain(play: Res<crate::Play>, seen: Res<Seen>, air: Res<Air>, paint: Res<Rain>, cam: Single<&Transform, (With<crate::MainCam>, Without<Streak>)>, mut streaks: Query<(&Streak, &mut Transform, &mut Visibility)>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let sky = seen.0;
    let eye = cam.translation;
    if let Some(m) = materials.get_mut(&paint.0) {
        let light = 0.35 + 0.6 * air.sun.w;
        m.base_color = Color::srgba(0.82 * light, 0.87 * light, 0.92 * light, 0.16 + 0.2 * sky.rain);
    }
    let fall = Vec3::new(sky.wind.x * 0.55, -10.5, sky.wind.y * 0.55);
    let lean = Quat::from_rotation_arc(Vec3::NEG_Y, fall.normalize());
    // By the clock on the wall: rain falls no faster when the day does.
    let t = air.drift.z;
    let indoors = play.game.world.hall_at(eye.xz()).is_some();
    let shown = if indoors { 0 } else { (smoothstep(0.0, 0.9, sky.rain) * STREAKS as f32) as u32 };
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
