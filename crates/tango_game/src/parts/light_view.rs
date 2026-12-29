// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The light on Tern Holm, and the clock on the headland that says when to
//! go over to it. Two beams go round while there is a flame, and whoever
//! is in the way of one sees the lens flash, from the holm or from the far
//! side of the bay.

use crate::rest::Settle;
use crate::roadside::{board_image, board_width, face};
use crate::scene::{paint, part, srgb};
use bevy::asset::RenderAssetUsages;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use tango_core::game::TIME_RATE;
use tango_core::light::TURN;
use tango_core::tide;
use tango_core::world::{Look, STRAND_CROWN};

/// How far a beam can be made out, m, and how wide it has got by then.
const REACH: f32 = 230.0;
const SPREAD: f32 = 11.0;

/// What goes round: the lens and both beams.
#[derive(Component)]
struct Lens;
#[derive(Component)]
struct Beam(f32);
/// The flash of it, turned to whoever is looking.
#[derive(Component)]
struct Glare;
/// What the flame lights round the foot of the tower.
#[derive(Component)]
struct Glow;
/// The panes, bright or dark.
#[derive(Component)]
struct Pane;
#[derive(Component)]
struct Hand;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, (hand.in_set(crate::Stage::Show), shine.in_set(crate::Stage::Surroundings)));
}

/// A long wedge of lit air down -Z, brightest along the middle of it and
/// gone at the end. It is a flat sheet, and `shine` keeps the flat of it to
/// whoever is looking.
fn wedge() -> Mesh {
    const ALONG: usize = 14;
    const ACROSS: usize = 6;
    let (mut at, mut normals, mut colours, mut index) = (Vec::new(), Vec::new(), Vec::new(), Vec::<u32>::new());
    for k in 0..=ALONG {
        // Closer together near the lamp, where it changes fastest.
        let f = (k as f32 / ALONG as f32).powi(2);
        for i in 0..=ACROSS {
            let s = i as f32 / ACROSS as f32 * 2.0 - 1.0;
            at.push([s * (0.35 + (SPREAD - 0.35) * f), 0.0, -REACH * f]);
            normals.push([0.0, 1.0, 0.0]);
            let lit = (1.0 - s * s).powi(2) * (1.0 - f).powi(2) / (1.0 + 5.0 * f);
            colours.push([lit, lit, lit, 1.0]);
        }
    }
    let w = ACROSS as u32 + 1;
    for k in 0..ALONG as u32 {
        for i in 0..ACROSS as u32 {
            let a = k * w + i;
            index.extend([a, a + 1, a + w, a + 1, a + w + 1, a + w]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
        .with_inserted_indices(Indices::U32(index))
}

/// A bright middle with a wide soft skirt.
fn flare() -> Image {
    const ACROSS: usize = 64;
    let mid = (ACROSS - 1) as f32 / 2.0;
    let data = (0..ACROSS * ACROSS)
        .flat_map(|n| {
            let r = (Vec2::new((n % ACROSS) as f32 - mid, (n / ACROSS) as f32 - mid).length() / mid).min(1.0);
            let v = ((1.0 - r).powi(4) + 1.6 * (1.0 - r * 5.0).max(0.0)).min(1.0);
            [(v * 255.0) as u8, (v * 255.0) as u8, (v * 255.0) as u8, 255]
        })
        .collect();
    Image::new(Extent3d { width: ACROSS as u32, height: ACROSS as u32, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD)
}

fn block(x: f32, y: f32, z: f32) -> Mesh {
    Mesh::from(Cuboid::new(x, y, z))
}

fn drum(radius: f32, tall: f32) -> Mesh {
    Mesh::from(Cylinder::new(radius, tall))
}

fn setup(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let (c, me, ma) = (&mut commands, &mut *meshes, &mut *materials);
    for ob in play.game.world.obstacles.iter().filter(|o| matches!(o.look, Look::Light | Look::TideClock)) {
        let root = c.spawn((Transform::from_translation(ob.centre).with_rotation(Quat::from_rotation_y(ob.yaw)), Visibility::Visible)).id();
        if ob.look == Look::Light { tower(c, me, ma, &mut images, root, ob.half) } else { clock(c, me, ma, &mut images, root, ob.half) }
    }
}

fn tower(c: &mut Commands, me: &mut Assets<Mesh>, ma: &mut Assets<StandardMaterial>, images: &mut Assets<Image>, root: Entity, h: Vec3) {
    let (white, red, iron, stone) = (paint(ma, 0xece8dc, 0.85), paint(ma, 0xb03a2c, 0.8), paint(ma, 0x24282c, 0.6), paint(ma, 0x6f6a62, 0.95));
    let (foot, top) = (1.6, 1.12);
    let width = |y: f32| foot + (top - foot) * ((y + h.y) / (2.0 * h.y));
    let ring = |y0: f32, y1: f32, out: f32| (Mesh::from(ConicalFrustum { radius_bottom: width(y0) + out, radius_top: width(y1) + out, height: y1 - y0 }), Transform::from_xyz(0.0, (y0 + y1) * 0.5, 0.0));
    let (mesh, at) = ring(-h.y, h.y, 0.0);
    part(c, me, root, mesh, white.clone(), at);
    // One red band, to tell it from every other light by day.
    let (mesh, at) = ring(h.y * 0.12, h.y * 0.56, 0.012);
    part(c, me, root, mesh, red.clone(), at);
    let floor = -h.y + 0.6;
    part(c, me, root, drum(foot + 0.22, 0.95), stone.clone(), Transform::from_xyz(0.0, floor - 0.32, 0.0));
    // The door, its step, and a window over it for each flight of stairs.
    let door = floor + 0.16;
    part(c, me, root, block(1.0, 2.0, 0.3), stone.clone(), Transform::from_xyz(0.0, door + 0.95, foot - 0.13));
    part(c, me, root, block(0.8, 1.82, 0.34), paint(ma, 0x2f6f73, 0.7), Transform::from_xyz(0.0, door + 0.9, foot - 0.11));
    part(c, me, root, block(1.3, 0.18, 0.7), stone, Transform::from_xyz(0.0, floor + 0.04, foot + 0.3));
    let dark = paint(ma, 0x20303a, 0.25);
    for (k, y) in [-0.1, 0.36, 0.76].into_iter().enumerate() {
        let turn = Quat::from_rotation_y([0.0, 1.9, -1.2][k]);
        part(c, me, root, block(0.34, 0.5, 0.12), dark.clone(), Transform::from_translation(Vec3::Y * h.y * y + turn * Vec3::Z * (width(h.y * y) - 0.03)).with_rotation(turn));
    }
    // The gallery and its rail.
    part(c, me, root, drum(1.72, 0.14), iron.clone(), Transform::from_xyz(0.0, h.y + 0.07, 0.0));
    for k in 0..12 {
        let a = k as f32 / 12.0 * TAU;
        part(c, me, root, block(0.035, 0.85, 0.035), iron.clone(), Transform::from_xyz(a.cos() * 1.62, h.y + 0.5, a.sin() * 1.62));
    }
    for y in [0.55, 0.92] {
        part(c, me, root, Mesh::from(Torus::new(1.6, 1.64)), iron.clone(), Transform::from_xyz(0.0, h.y + y, 0.0));
    }
    // The lantern: glass all round, and a red cap with a ball on it.
    let lamp = h.y + 1.15;
    part(c, me, root, drum(1.02, 0.5), white, Transform::from_xyz(0.0, h.y + 0.36, 0.0));
    let glass = ma.add(StandardMaterial { base_color: srgb(0x5d6f74).with_alpha(0.35), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.1, ..default() });
    c.spawn((Pane, Mesh3d(me.add(drum(0.92, 1.15))), MeshMaterial3d(glass), Transform::from_xyz(0.0, lamp, 0.0), NotShadowCaster, ChildOf(root)));
    for k in 0..8 {
        let a = k as f32 / 8.0 * TAU;
        part(c, me, root, block(0.045, 1.2, 0.045), iron.clone(), Transform::from_xyz(a.cos() * 0.94, lamp, a.sin() * 0.94));
    }
    part(c, me, root, Mesh::from(Cone { radius: 1.22, height: 0.75 }), red.clone(), Transform::from_xyz(0.0, lamp + 0.95, 0.0));
    part(c, me, root, Mesh::from(Sphere::new(0.13)), red, Transform::from_xyz(0.0, lamp + 1.4, 0.0));

    let lens = c.spawn((Lens, Transform::from_xyz(0.0, lamp, 0.0), Visibility::Visible, ChildOf(root))).id();
    let brass = paint(ma, 0xb08a3c, 0.35);
    for sz in [-1.0, 1.0] {
        part(c, me, lens, drum(0.42, 0.06), brass.clone(), Transform::from_xyz(0.0, 0.0, sz * 0.4).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
    }
    part(c, me, lens, drum(0.3, 0.1), brass, Transform::from_xyz(0.0, -0.52, 0.0));
    let air = ma.add(StandardMaterial { base_color: Color::BLACK, unlit: true, alpha_mode: AlphaMode::Add, cull_mode: None, double_sided: true, fog_enabled: false, ..default() });
    let shape = me.add(wedge());
    for turn in [0.0, PI] {
        c.spawn((Beam(turn), Mesh3d(shape.clone()), MeshMaterial3d(air.clone()), Transform::from_rotation(Quat::from_rotation_y(turn)), Visibility::Hidden, NotShadowCaster, NotShadowReceiver, ChildOf(lens)));
    }
    let bright = ma.add(StandardMaterial { base_color: Color::BLACK, base_color_texture: Some(images.add(flare())), unlit: true, alpha_mode: AlphaMode::Add, fog_enabled: false, ..default() });
    c.spawn((Glare, Mesh3d(me.add(Rectangle::new(2.0, 2.0))), MeshMaterial3d(bright), Transform::IDENTITY, Visibility::Hidden, NotShadowCaster, NotShadowReceiver));
    c.spawn((Glow, PointLight { color: Color::srgb(1.0, 0.83, 0.56), intensity: 0.0, range: 45.0, shadows_enabled: false, ..default() }, Transform::from_xyz(0.0, lamp + 0.4, 0.0), ChildOf(root)));
}

/// How far round the dial the hand is with the tide at `phase`, clockwise
/// from the top: high water is at the top and low water at the foot.
fn round(phase: f32) -> f32 {
    (phase - 0.5) * TAU
}

fn clock(c: &mut Commands, me: &mut Assets<Mesh>, ma: &mut Assets<StandardMaterial>, images: &mut Assets<Image>, root: Entity, h: Vec3) {
    let (wood, cream, iron) = (paint(ma, 0x5b5046, 0.95), paint(ma, 0xeee8d5, 0.8), paint(ma, 0x23262b, 0.6));
    let (green, blue) = (paint(ma, 0x3f8f5a, 0.7), paint(ma, 0x2f6fa8, 0.7));
    part(c, me, root, block(0.14, h.y * 2.0, 0.12), wood.clone(), Transform::from_xyz(0.0, -0.05, -0.05));
    let up = Vec3::Y * (h.y - 0.6);
    let flat = Quat::from_rotation_x(FRAC_PI_2);
    part(c, me, root, drum(0.62, 0.05), wood, Transform::from_translation(up).with_rotation(flat));
    part(c, me, root, drum(0.58, 0.06), cream, Transform::from_translation(up + Vec3::Z * 0.004).with_rotation(flat));
    // The ring round the face: green for as long as the sands lie bare.
    let (from, to) = tide::bare(0.0, STRAND_CROWN);
    let bare = ((to - from) / tide::TURN) as f32 * PI;
    const TICKS: usize = 72;
    for k in 0..TICKS {
        let a = (k as f32 + 0.5) / TICKS as f32 * TAU;
        let dry = (a - PI).abs() < bare;
        let out = Vec3::new(a.sin(), a.cos(), 0.0);
        part(c, me, root, block(0.047, 0.11, 0.02), if dry { green.clone() } else { blue.clone() }, Transform::from_translation(up + out * 0.49 + Vec3::Z * 0.034).with_rotation(Quat::from_rotation_z(-a)));
    }
    let hand = c.spawn((Hand, Transform::from_translation(up + Vec3::Z * 0.055), Visibility::Visible, ChildOf(root))).id();
    part(c, me, hand, block(0.045, 0.5, 0.014), iron.clone(), Transform::from_xyz(0.0, 0.17, 0.0));
    part(c, me, hand, block(0.1, 0.1, 0.014), iron.clone(), Transform::from_xyz(0.0, 0.36, 0.0).with_rotation(Quat::from_rotation_z(PI / 4.0)));
    part(c, me, hand, drum(0.055, 0.03), iron, Transform::from_rotation(flat));
    // And underneath, where it is for.
    let words = "TERN HOLM";
    let dot = 0.0125;
    let (long, tall) = (board_width(words) as f32 * dot, board_image(words, 0, 0).height() as f32 * dot);
    let sign = c.spawn((Transform::from_xyz(0.0, h.y - 1.36, 0.02), Visibility::Visible, ChildOf(root))).id();
    part(c, me, sign, block(long + 0.05, tall + 0.04, 0.03), paint(ma, 0x1f3550, 0.8), Transform::IDENTITY);
    let lettered = ma.add(StandardMaterial { base_color_texture: Some(images.add(board_image(words, 0x1f3550, 0xf0e6cf))), perceptual_roughness: 0.8, ..default() });
    part(c, me, sign, face(-long * 0.5, long * 0.5, tall, 0.017, false), lettered, Transform::IDENTITY);
}

fn hand(play: Res<crate::Play>, mut hands: Query<&mut Transform, With<Hand>>) {
    for mut at in &mut hands {
        let to = at.with_rotation(Quat::from_rotation_z(-round(tide::phase(play.game.clock))));
        at.settle(to);
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn shine(
    play: Res<crate::Play>,
    time: Res<Time>,
    mut lens: Query<(&mut Transform, &GlobalTransform), (With<Lens>, Without<Glare>, Without<Beam>)>,
    mut beams: Query<(&Beam, &mut Transform, &mut Visibility, &MeshMaterial3d<StandardMaterial>), (Without<Glare>, Without<Lens>)>,
    mut glare: Query<(&mut Transform, &mut Visibility, &MeshMaterial3d<StandardMaterial>), (With<Glare>, Without<Lens>)>,
    mut glow: Query<&mut PointLight, With<Glow>>,
    panes: Query<&MeshMaterial3d<StandardMaterial>, With<Pane>>,
    cam: Single<&Transform, (With<crate::MainCam>, Without<Lens>, Without<Glare>, Without<Beam>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut flame: Local<Option<f32>>,
) {
    let game = &play.game;
    let burns = game.light_burns();
    let dt = if play.paused || play.waiting { 0.0 } else { play.fixed_dt.unwrap_or(time.delta_secs()).min(0.1) };
    let was = flame.unwrap_or(burns as u8 as f32);
    // It takes a moment to come up and to die down.
    let now = if burns { (was + dt / 3.0).min(1.0) } else { (was - dt / 3.0).max(0.0) };
    let changed = *flame != Some(now);
    *flame = Some(now);
    if changed {
        for mut light in &mut glow {
            light.intensity = 500_000.0 * now;
        }
        for handle in &panes {
            if let Some(m) = materials.get_mut(&handle.0) {
                m.base_color = srgb(if now > 0.0 { 0xffe0a0 } else { 0x5d6f74 }).with_alpha(0.35 + 0.35 * now);
                m.emissive = LinearRgba::rgb(7.0, 4.6, 1.9) * now;
            }
        }
    }
    let turn = (game.clock / TIME_RATE / TURN).rem_euclid(1.0) as f32 * TAU;
    let Ok((mut at, place)) = lens.single_mut() else { return };
    let to = at.with_rotation(Quat::from_rotation_y(-turn));
    if now > 0.0 {
        at.settle(to);
    }
    let sky = game.sky_at(tango_core::island::LIGHT);
    // Thicker air shows more of a beam, and lets less of it through.
    let night = 1.0 - ((game.light_at(tango_core::island::LIGHT) + 0.05) / 0.25).clamp(0.0, 0.85);
    let lamp = place.translation();
    let eye = cam.translation - lamp;
    for (beam, mut at, mut seen, handle) in &mut beams {
        seen.set_if_neq(if now > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
        if now > 0.0 && let Some(m) = materials.get_mut(&handle.0) {
            let round = Quat::from_rotation_y(beam.0);
            let to_eye = (place.rotation() * round).inverse() * eye;
            at.rotation = round * Quat::from_rotation_z(-to_eye.x.atan2(to_eye.y));
            let k = now * night * (0.2 + 0.25 * sky.fog.max(sky.rain));
            m.base_color = LinearRgba::rgb(1.0 * k, 0.86 * k, 0.6 * k).into();
        }
    }
    let far = eye.length().max(0.1);
    for (mut at, mut seen, handle) in &mut glare {
        let through = (-1.6 * far / sky.visibility()).exp() * now;
        seen.set_if_neq(if through > 0.01 { Visibility::Visible } else { Visibility::Hidden });
        if through <= 0.01 {
            continue;
        }
        // Where the beams point just now: straight down the lens, both ways.
        let beam = place.rotation() * Vec3::Z;
        let on = beam.dot(eye / far).abs().powi(90);
        let size = (0.9 + far * 0.018) * (0.55 + 1.1 * on);
        // Out in front of the glass, so the lantern does not hide it.
        *at = Transform::from_translation(lamp + eye / far * 1.8_f32.min(far * 0.5)).with_rotation(cam.rotation).with_scale(Vec3::splat(size));
        if let Some(m) = materials.get_mut(&handle.0) {
            let k = through * (0.45 + 0.55 * night) * (0.7 + 3.0 * on);
            m.base_color = LinearRgba::rgb(k, k * 0.86, k * 0.58).into();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hand_is_in_the_green_while_the_sands_are_bare() {
        let (from, to) = tide::bare(0.0, STRAND_CROWN);
        let bare = ((to - from) / tide::TURN) as f32 * PI;
        for k in 0..200 {
            let t = k as f64 * 500.0;
            let a = round(tide::phase(t)).rem_euclid(TAU);
            if (tide::level(t) - STRAND_CROWN).abs() > 0.02 {
                assert_eq!((a - PI).abs() < bare, tide::level(t) < STRAND_CROWN, "at {t}");
            }
        }
    }
}
