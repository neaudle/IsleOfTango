// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where a load is wanted (`tango_core::drops`): a mat with the same picture
//! on it as its card on the job board, and a cane with a flag to match. The
//! flag is up while the load is still to come, and slides down and furls the
//! moment it is on the mat. Its lamp burns after dark, and by day too while
//! the rover has the load. The band by the cane is in the colour whoever it
//! is for goes about in, as their name is on the card.
//!
//! The cane is only a whip: the rover pushes it over and it springs back.

use crate::pictures::{TALL as DOTS_DOWN, WIDE as DOTS_ACROSS, ground, picture};
use crate::rest::in_detail;
use crate::scene::{paint, part, srgb};
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageAddressMode;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use tango_core::board::Job;
use tango_core::drops::{Drop, TALL, Want};
use tango_core::game::DUSK;
use tango_core::icon::Icon;

/// The cloth, m, and how many strips it folds in.
const CLOTH: Vec2 = Vec2::new(0.56, 0.42);
const STRIPS: usize = 6;
/// Pixels along the side of the picture on it.
const SIDE: usize = 128;
const CREAM: u32 = 0xf2ecd9;
/// Where the middle of the furled cloth hangs, over the ground, m.
const LOW: f32 = 0.34;
/// How long it takes up or down, s.
const HOIST: f32 = 0.9;

#[derive(Component)]
struct Cane {
    job: Job,
    /// 0 down .. 1 up.
    up: f32,
    /// How far it is bent over, radians about x and z, and how fast it is going.
    lean: Vec2,
    going: Vec2,
    lamp: Handle<StandardMaterial>,
    lit: Option<bool>,
}

/// The cloth, from its first strip on: which cane, and which strip.
#[derive(Component)]
struct Strip(Entity, usize);

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, fly.in_set(crate::Stage::Surroundings));
}

/// The picture on a flag and its mat, in cream on the colour of its card.
fn painted(icon: Icon, colour: u32, band: u32) -> Image {
    // Room round the picture, in its own dots, and the band down the hoist.
    const EDGE: f32 = 2.5;
    const BAND: f32 = 0.13;
    const TAPS: usize = 3;
    let rows = picture(icon);
    let dot = (DOTS_ACROSS as f32 + EDGE * 2.0).max(DOTS_DOWN as f32 + EDGE * 2.0);
    let at = |u: f32, v: f32| {
        if u < BAND {
            return band;
        }
        let u = (u - BAND) / (1.0 - BAND);
        let (x, y) = (u * dot - (dot - DOTS_ACROSS as f32) * 0.5, v * dot - (dot - DOTS_DOWN as f32) * 0.5);
        let on = x >= 0.0 && y >= 0.0 && rows.get(y as usize).and_then(|r| r.as_bytes().get(x as usize)) == Some(&b'#');
        if on { CREAM } else { colour }
    };
    let mut data = Vec::with_capacity(SIDE * SIDE * 4);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let mut sum = [0u32; 3];
            for tap in 0..TAPS * TAPS {
                let u = (x as f32 + (tap % TAPS) as f32 / TAPS as f32) / SIDE as f32;
                let v = (y as f32 + (tap / TAPS) as f32 / TAPS as f32) / SIDE as f32;
                let c = at(u, v);
                for (s, shift) in sum.iter_mut().zip([16, 8, 0]) {
                    *s += c >> shift & 0xff;
                }
            }
            data.extend(sum.map(|s| (s / (TAPS * TAPS) as u32) as u8));
            data.push(255);
        }
    }
    crate::grain::picture(data, SIDE, TextureFormat::Rgba8UnormSrgb, ImageAddressMode::ClampToEdge)
}

/// One strip of the cloth, from its near edge at the origin out along x.
fn strip(k: usize) -> Mesh {
    let (wide, half) = (CLOTH.x / STRIPS as f32, CLOTH.y * 0.5);
    let (a, b) = (k as f32 / STRIPS as f32, (k + 1) as f32 / STRIPS as f32);
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0, -half, 0.0], [wide, -half, 0.0], [wide, half, 0.0], [0.0, half, 0.0]])
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; 4])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[a, 1.0], [b, 1.0], [b, 0.0], [a, 0.0]])
        .with_inserted_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3]))
}

/// How the mat lies, and how big it is: spread over the top of the crate, or
/// on the ground with a border showing round the load.
fn spread(play: &crate::Play, d: &Drop) -> (Transform, Vec2) {
    let world = &play.game.world;
    if let Some(ob) = d.table(world) {
        let top = Vec3::new(ob.centre.x, d.at.y, ob.centre.z);
        return (Transform::from_translation(top).with_rotation(Quat::from_rotation_y(ob.yaw)), Vec2::new(ob.half.x, ob.half.z) * 2.0 - 0.04);
    }
    let lie = Quat::from_rotation_arc(Vec3::Y, world.normal(d.at.x, d.at.z));
    let side = d.half.x.max(d.half.z) * 2.0 + 0.3;
    (Transform::from_translation(d.at).with_rotation(lie), Vec2::new(d.half.x * 2.0 + 0.3, d.half.z * 2.0 + 0.3).max(Vec2::splat(side * 0.62)))
}

fn setup(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let bamboo = paint(&mut materials, 0xcdb27a, 0.7);
    let strips: Vec<_> = (0..STRIPS).map(|k| meshes.add(strip(k))).collect();
    for d in play.game.drops() {
        // A parcel has a brown picture on its card, whoever it is for.
        let colour = if matches!(d.job, Job::Errand(_)) { 0x9a6b3c } else { ground(d.icon) };
        let print = images.add(painted(d.icon, colour, play.game.people[d.who].build.top));
        let cloth = materials.add(StandardMaterial { base_color_texture: Some(print.clone()), perceptual_roughness: 0.95, reflectance: 0.1, double_sided: true, cull_mode: None, ..default() });

        let (lie, size) = spread(&play, &d);
        let mat = commands.spawn((lie, Visibility::Visible)).id();
        part(&mut commands, &mut meshes, mat, Mesh::from(Cuboid::new(size.x, 0.016, size.y)), paint(&mut materials, 0xb9a57c, 1.0), Transform::from_xyz(0.0, 0.006, 0.0));
        let face = Mesh::from(Rectangle::new(size.x - 0.06, size.y - 0.06));
        part(&mut commands, &mut meshes, mat, face, cloth.clone(), Transform::from_xyz(0.0, 0.0155, 0.0).with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)));

        let lamp = materials.add(StandardMaterial { base_color: srgb(0x6a6250), perceptual_roughness: 0.3, ..default() });
        let foot = d.cane(&play.game);
        let up = if matches!(play.game.want(&d), Want::Out | Want::Coming) { 1.0 } else { 0.0 };
        let cane = commands.spawn((Cane { job: d.job, up, lean: Vec2::ZERO, going: Vec2::ZERO, lamp: lamp.clone(), lit: None }, Transform::from_translation(foot), Visibility::Visible)).id();
        part(&mut commands, &mut meshes, cane, Mesh::from(Cylinder::new(0.011, TALL + 0.35)), bamboo.clone(), Transform::from_xyz(0.0, TALL * 0.5 - 0.125, 0.0));
        part(&mut commands, &mut meshes, cane, Mesh::from(Sphere::new(0.034)), lamp, Transform::from_xyz(0.0, TALL + 0.07, 0.0));
        // Each strip hangs on the edge of the one before it.
        let mut on = cane;
        for (k, mesh) in strips.iter().enumerate() {
            on = commands.spawn((Strip(cane, k), Mesh3d(mesh.clone()), MeshMaterial3d(cloth.clone()), Transform::IDENTITY, NotShadowCaster, ChildOf(on))).id();
        }
    }
}

/// How one strip of the cloth lies against the one before it: streaming out
/// and rippling when it is up, and wound round the cane when it is down.
fn ripple(k: usize, up: f32, t: f32, wind: f32) -> Quat {
    let blow = (wind / 5.5).clamp(0.2, 1.8);
    let wave = (t * (3.2 + 2.6 * blow) - k as f32 * 1.05).sin() * (0.1 + 0.05 * k as f32) * blow.min(1.2);
    // In light airs it sags.
    let sag = if k == 0 { -0.75 * (1.0 - blow).max(0.0) } else { 0.0 };
    let open = up * up * (3.0 - 2.0 * up);
    Quat::from_rotation_y(wave * open + if k == 0 { 0.0 } else { 1.9 * (1.0 - open) }) * Quat::from_rotation_z(sag * open)
}

fn fly(
    play: Res<crate::Play>,
    time: Res<Time>,
    mut canes: Query<(&mut Cane, &mut Transform), Without<Strip>>,
    mut strips: Query<(&Strip, &mut Transform), Without<Cane>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    cam: Single<(&Transform, &Projection), (With<crate::MainCam>, Without<Cane>, Without<Strip>)>,
) {
    let dt = if play.paused || play.waiting { 0.0 } else { play.fixed_dt.unwrap_or(time.delta_secs()).min(0.05) };
    let (game, t) = (&play.game, time.elapsed_secs());
    let dark = game.light() < DUSK;
    let drops = game.drops();
    for (mut cane, mut at) in &mut canes {
        let Some(d) = drops.iter().find(|d| d.job == cane.job) else { continue };
        let want = game.want(d);
        let up = matches!(want, Want::Out | Want::Coming);
        let to = f32::from(up);
        if cane.up != to {
            cane.up += (to - cane.up).clamp(-dt / HOIST, dt / HOIST);
        }
        let lit = up && (dark || want == Want::Coming);
        if cane.lit != Some(lit) {
            cane.lit = Some(lit);
            if let Some(m) = materials.get_mut(&cane.lamp) {
                m.base_color = srgb(if lit { 0xffd890 } else { 0x6a6250 });
                m.emissive = if lit { LinearRgba::rgb(9.0, 5.0, 1.4) } else { LinearRgba::BLACK };
            }
        }
        // The rover leans on it for as long as it stands where the cane does.
        let r = &game.rover;
        let q = r.rot.inverse() * (at.translation + Vec3::Y * 0.12 - r.pos);
        let (wide, long) = (r.spec.body_half.x + 0.11, r.spec.body_half.z + 0.05);
        let deep = (wide - q.x.abs()).min(long - q.z.abs());
        let pushed = if deep > 0.0 && q.y.abs() < 0.5 {
            // Out of the nearest side, and flat enough to go under it.
            let out = if wide - q.x.abs() < long - q.z.abs() { Vec3::X * q.x.signum() } else { Vec3::Z * q.z.signum() };
            let way = r.rot * out;
            Vec2::new(way.z, -way.x) * (0.35 + deep * 6.0).min(1.35)
        } else {
            Vec2::ZERO
        };
        let (lean, going) = (cane.lean, cane.going);
        if dt > 0.0 && (lean != pushed || going != Vec2::ZERO) {
            // A stiff spring with little to stop it: it shivers when let go.
            let steps = 4;
            let h = dt / steps as f32;
            let (mut lean, mut going) = (lean, going);
            for _ in 0..steps {
                going += ((pushed - lean) * 190.0 - going * if pushed == Vec2::ZERO { 3.2 } else { 24.0 }) * h;
                lean += going * h;
            }
            if (lean - pushed).length() < 1e-3 && going.length() < 1e-2 {
                (lean, going) = (pushed, Vec2::ZERO);
            }
            (cane.lean, cane.going) = (lean, going);
        }
        let turn = Quat::from_scaled_axis(Vec3::new(cane.lean.x, 0.0, cane.lean.y));
        if at.rotation != turn {
            at.rotation = turn;
        }
    }
    let wind = game.sky.wind;
    let downwind = Quat::from_rotation_y((-wind.y).atan2(wind.x));
    for (Strip(on, k), mut at) in &mut strips {
        let Ok((cane, foot)) = canes.get(*on) else { continue };
        let moving = cane.up > 0.0 && cane.up < 1.0;
        if !moving && (cane.up == 0.0 && at.rotation != Quat::IDENTITY || !in_detail(cam.0, cam.1, foot.translation, CLOTH.x * 1.5) && at.rotation != Quat::IDENTITY) {
            continue;
        }
        let phase = t + foot.translation.x * 0.7;
        let place = if *k == 0 {
            Transform::from_xyz(0.0, LOW + (TALL - CLOTH.y * 0.5 - 0.02 - LOW) * cane.up, 0.0).with_rotation(downwind * ripple(0, cane.up, phase, wind.length()))
        } else {
            Transform::from_xyz(CLOTH.x / STRIPS as f32, 0.0, 0.0).with_rotation(ripple(*k, cane.up, phase, wind.length()))
        };
        *at = place;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flag_streams_out_when_it_is_up_and_winds_in_when_it_is_down() {
        let reach = |up: f32| {
            let mut far = 0.0f32;
            let (mut at, mut turn) = (Vec3::ZERO, Quat::IDENTITY);
            for k in 0..STRIPS {
                turn *= ripple(k, up, 1.0, 5.0);
                at += turn * Vec3::X * (CLOTH.x / STRIPS as f32);
                far = far.max(at.length());
            }
            far
        };
        assert!(reach(1.0) > CLOTH.x * 0.85, "{}", reach(1.0));
        assert!(reach(0.0) < CLOTH.x * 0.3, "{}", reach(0.0));
    }
}
