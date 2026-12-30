// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Tango TV dish on the shoulder, and the set by the depot yard. What is
//! on is `tango_core::telly`'s business; here it is lettered onto the glass,
//! or there is snow. The set lights the ground in front of it after dark.

use crate::pictures::picture;
use crate::roadside::glyph;
use crate::scene::{paint, part, srgb};
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::FRAC_PI_2;
use tango_core::game::Game;
use tango_core::icon::Icon;
use tango_core::telly::{LETTERS, Showing};
use tango_core::world::Look;

const WIDE: usize = LETTERS * 6 + 8;
const TALL: usize = 100;
/// The glass, m.
const GLASS: Vec2 = Vec2::new(0.8, 0.6);
/// Nobody can read it from further off than this, m.
const LEGIBLE: f32 = 70.0;

#[derive(Component)]
struct Screen(Handle<Image>);
#[derive(Component)]
struct Spill;
/// The lamp on the dish.
#[derive(Component)]
struct Lamp(Handle<StandardMaterial>);

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(Update, (tune, blink).in_set(crate::Stage::Show));
}

fn block(x: f32, y: f32, z: f32) -> Mesh {
    Mesh::from(Cuboid::new(x, y, z))
}

fn setup(mut commands: Commands, play: Res<crate::Play>, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let (c, me, ma) = (&mut commands, &mut *meshes, &mut *materials);
    for ob in play.game.world.obstacles.iter().filter(|o| matches!(o.look, Look::Dish | Look::Telly)) {
        let root = c.spawn((Transform::from_translation(ob.centre).with_rotation(Quat::from_rotation_y(ob.yaw)), Visibility::Visible)).id();
        if ob.look == Look::Dish { dish(c, me, ma, root, ob.half) } else { set(c, me, ma, &mut images, root, ob.half) }
    }
}

/// An old tracking dish, tipped up at the mast on the saddle, on a post with
/// its cabinet standing open.
fn dish(c: &mut Commands, me: &mut Assets<Mesh>, ma: &mut Assets<StandardMaterial>, root: Entity, h: Vec3) {
    let (steel, white, rust, red) = (paint(ma, 0x7f8a8c, 0.6), paint(ma, 0xe4ddcb, 0.7), paint(ma, 0x8a5a3c, 0.9), paint(ma, 0xb8372b, 0.7));
    part(c, me, root, Mesh::from(Cylinder::new(0.13, h.y * 2.0)), steel.clone(), Transform::IDENTITY);
    // Three stays down to the turf.
    for k in 0..3 {
        let a = k as f32 * std::f32::consts::TAU / 3.0 + 0.5;
        let foot = Vec3::new(a.sin() * 1.1, -h.y + 0.5, a.cos() * 1.1);
        let head = Vec3::Y * (h.y * 0.25);
        let run = head - foot;
        part(c, me, root, Mesh::from(Cylinder::new(0.035, run.length())), steel.clone(), Transform::from_translation((head + foot) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, run.normalize())));
    }
    // The bowl in rings, each standing further forward than the last.
    let bowl = c.spawn((Transform::from_xyz(0.0, h.y + 0.1, 0.15).with_rotation(Quat::from_rotation_x(-0.22)), Visibility::Visible, ChildOf(root))).id();
    let across = 1.55;
    const RINGS: usize = 6;
    for k in 0..RINGS {
        let (a, b) = (k as f32 / RINGS as f32, (k + 1) as f32 / RINGS as f32);
        let deep = 0.52;
        let ring = ConicalFrustum { radius_top: across * b, radius_bottom: across * a, height: deep * (b * b - a * a) };
        let mid = deep * (a * a + b * b) * 0.5;
        // The outermost is painted, so it reads as a landmark from the bay.
        let skin = if k == RINGS - 1 { 0xb8372b } else { 0xe4ddcb };
        let skin = ma.add(StandardMaterial { base_color: srgb(skin), perceptual_roughness: 0.7, cull_mode: None, double_sided: true, ..default() });
        let mut shell = ring.mesh().build();
        open(&mut shell);
        part(c, me, bowl, shell, skin, Transform::from_xyz(0.0, 0.0, mid).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
    }
    for k in 0..3 {
        let a = k as f32 * std::f32::consts::TAU / 3.0;
        let (rim, tip) = (Vec3::new(a.sin() * 1.2, a.cos() * 1.2, 0.32), Vec3::Z * 1.15);
        let run = tip - rim;
        part(c, me, bowl, Mesh::from(Cylinder::new(0.02, run.length())), steel.clone(), Transform::from_translation((rim + tip) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, run.normalize())));
    }
    part(c, me, bowl, Mesh::from(Cylinder::new(0.09, 0.26)), red, Transform::from_xyz(0.0, 0.0, 1.15).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
    // The aerial that throws it down to the village, and the cabinet.
    part(c, me, root, block(0.05, 1.5, 0.05), steel.clone(), Transform::from_xyz(0.0, h.y + 0.8, -0.35));
    for y in [0.9, 1.15, 1.4] {
        part(c, me, root, block(0.9 - 0.25 * (y - 0.9), 0.03, 0.03), steel.clone(), Transform::from_xyz(0.0, h.y + y, -0.35));
    }
    part(c, me, root, block(0.5, 0.8, 0.34), rust.clone(), Transform::from_xyz(0.0, -h.y + 1.15, -0.28));
    part(c, me, root, block(0.03, 0.76, 0.46), white, Transform::from_xyz(0.27, -h.y + 1.15, -0.64));
    let lamp = ma.add(StandardMaterial { base_color: srgb(0x332c28), ..default() });
    // On a stalk, or the rim hides it from anyone looking up from the yard.
    part(c, me, root, block(0.05, 1.0, 0.05), steel.clone(), Transform::from_xyz(0.0, h.y + 1.7, -0.35));
    c.spawn((Lamp(lamp.clone()), Mesh3d(me.add(Sphere::new(0.15))), MeshMaterial3d(lamp), Transform::from_xyz(0.0, h.y + 2.3, -0.35), ChildOf(root)));
}

/// Take the ends off a frustum: only its side is wanted.
fn open(mesh: &mut Mesh) {
    use bevy::mesh::{Indices, VertexAttributeValues};
    let Some(VertexAttributeValues::Float32x3(normals)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL).cloned() else { return };
    let Some(Indices::U32(index)) = mesh.indices().cloned() else { return };
    let side = |t: &[u32]| t.iter().any(|&i| normals[i as usize][1].abs() < 0.999);
    mesh.insert_indices(Indices::U32(index.chunks(3).filter(|t| side(t)).flatten().copied().collect()));
}

/// A television in a wooden case, up on a fish crate, with a bit of tin over
/// it against the rain and a coat hanger for an aerial.
fn set(c: &mut Commands, me: &mut Assets<Mesh>, ma: &mut Assets<StandardMaterial>, images: &mut Assets<Image>, root: Entity, h: Vec3) {
    let (wood, case, dark, tin, brass) = (paint(ma, 0x8a6a45, 0.9), paint(ma, 0x7a4326, 0.45), paint(ma, 0x1b1a1c, 0.6), paint(ma, 0x2f6f73, 0.6), paint(ma, 0xc9a24a, 0.4));
    let ground = -h.y + 0.6;
    let shelf = ground + 0.62;
    // The crate, on end.
    for x in [-1.0, 1.0] {
        part(c, me, root, block(0.05, 0.62, 0.56), wood.clone(), Transform::from_xyz(x * 0.42, ground + 0.31, 0.0));
    }
    for y in [0.03, 0.33, 0.6] {
        part(c, me, root, block(0.84, 0.05, 0.56), wood.clone(), Transform::from_xyz(0.0, ground + y, 0.0));
    }
    // The case, its deep back and the panel with two knobs down the side.
    let mid = shelf + 0.41;
    part(c, me, root, block(1.16, 0.8, 0.42), case.clone(), Transform::from_xyz(0.0, mid, 0.02));
    part(c, me, root, block(0.7, 0.5, 0.3), dark.clone(), Transform::from_xyz(-0.08, mid, -0.3));
    part(c, me, root, block(GLASS.x + 0.08, GLASS.y + 0.08, 0.03), dark.clone(), Transform::from_xyz(-0.12, mid, 0.235));
    for y in [0.2, 0.02] {
        part(c, me, root, Mesh::from(Cylinder::new(0.055, 0.06)), brass.clone(), Transform::from_xyz(0.44, mid + y, 0.25).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
    }
    for k in 0..4 {
        part(c, me, root, block(0.16, 0.015, 0.02), dark.clone(), Transform::from_xyz(0.44, mid - 0.14 - 0.05 * k as f32, 0.235));
    }
    // Its bit of roof on four sticks.
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        part(c, me, root, block(0.05, 1.75, 0.05), wood.clone(), Transform::from_xyz(x * 0.68, ground + 0.87, z * 0.36 - 0.05));
    }
    part(c, me, root, block(1.6, 0.03, 1.0), tin, Transform::from_xyz(0.0, ground + 1.78, 0.02).with_rotation(Quat::from_rotation_x(0.1)));
    for s in [-1.0, 1.0] {
        part(c, me, root, block(0.015, 0.5, 0.015), brass.clone(), Transform::from_xyz(0.42 + s * 0.13, ground + 2.02, -0.2).with_rotation(Quat::from_rotation_z(-s * 0.5)));
    }
    let size = Extent3d { width: WIDE as u32, height: TALL as u32, depth_or_array_layers: 1 };
    let image = images.add(Image::new_fill(size, TextureDimension::D2, &[0, 0, 0, 255], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default()));
    // Matt, or the light it throws shows in it as a white spot over the words.
    let glass = ma.add(StandardMaterial { base_color: Color::BLACK, emissive: LinearRgba::rgb(1.6, 1.6, 1.6), emissive_texture: Some(image.clone()), perceptual_roughness: 1.0, reflectance: 0.0, ..default() });
    c.spawn((Screen(image), Mesh3d(me.add(Rectangle::new(GLASS.x, GLASS.y))), MeshMaterial3d(glass), Transform::from_xyz(-0.12, mid, 0.254), NotShadowCaster, ChildOf(root)));
    c.spawn((Spill, PointLight { color: srgb(0xa9c8ff), intensity: 26_000.0, range: 7.0, shadows_enabled: false, ..default() }, Transform::from_xyz(-0.12, mid, 0.9), ChildOf(root)));
}

/// Paint whatever is on, and only when it has changed and can be seen.
fn tune(play: Res<crate::Play>, cam: Single<&Transform, (With<crate::MainCam>, Without<Screen>)>, screens: Query<(&Screen, &GlobalTransform, &MeshMaterial3d<StandardMaterial>)>, mut images: ResMut<Assets<Image>>, mut materials: ResMut<Assets<StandardMaterial>>, mut spill: Query<&mut PointLight, With<Spill>>, mut last: Local<Option<(Showing, u64)>>) {
    let game = &play.game;
    let Ok((screen, at, paint)) = screens.single() else { return };
    if cam.translation.distance(at.translation()) > LEGIBLE {
        return;
    }
    let on = game.showing();
    // Snow moves by itself; the rest only when the clock on it does.
    let beat = if on == Showing::Snow { (game.clock / 2.4) as u64 } else { (game.clock / 60.0) as u64 };
    if *last == Some((on, beat)) {
        return;
    }
    *last = Some((on, beat));
    if let Some(image) = images.get_mut(&screen.0) {
        image.data = Some(if on == Showing::Snow { snow(beat) } else { frame(game, on) });
    }
    // The material has to be touched for the new picture to be bound.
    materials.get_mut(&paint.0);
    let flicker = if on == Showing::Snow { 0.7 + 0.3 * (beat % 7) as f32 / 6.0 } else { 1.0 };
    for mut light in &mut spill {
        light.intensity = 26_000.0 * flicker;
    }
}

fn snow(beat: u64) -> Vec<u8> {
    let mut n = beat.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    let bar = (beat * 5) as usize % (TALL + 30);
    let mut data = Vec::with_capacity(WIDE * TALL * 4);
    for y in 0..TALL {
        for _ in 0..WIDE {
            n ^= n << 13;
            n ^= n >> 7;
            n ^= n << 17;
            let v = (n >> 40) as u8 as u32;
            // A dark band rolls down it, as they do.
            let v = if (bar.saturating_sub(16)..bar).contains(&y) { v / 3 } else { v * 3 / 4 };
            data.extend([v as u8, v as u8, (v + 12).min(255) as u8, 255]);
        }
    }
    data
}

fn frame(game: &Game, on: Showing) -> Vec<u8> {
    let (ground, ink, icon) = match on {
        Showing::Card => (0x21405e, 0xf6e7b8, Icon::Peak),
        Showing::Weather => (0x2a5d7c, 0xf4f1e4, Icon::Sun),
        Showing::Tides => (0x1f5f5c, 0xe8f3e2, Icon::Light),
        Showing::Boat => (0x7a3a2a, 0xf8e6cb, Icon::Boat),
        _ => (0x5c4a78, 0xf6ead8, Icon::Question),
    };
    let mut sheet = vec![ground; WIDE * TALL];
    let mut dot = |x: usize, y: usize, c: u32| {
        if x < WIDE && y < TALL {
            sheet[y * WIDE + x] = c;
        }
    };
    let (title, lines) = game.bulletin();
    for y in 0..14 {
        for x in 0..WIDE {
            dot(x, y, ink);
        }
    }
    let mut write = |x: usize, y: usize, text: &str, c: u32, big: usize| {
        for (k, letter) in text.to_uppercase().chars().enumerate() {
            for (row, bits) in glyph(letter).into_iter().enumerate() {
                for bit in (0..5).filter(|b| bits >> (4 - b) & 1 == 1) {
                    for (dx, dy) in (0..big * big).map(|n| (n % big, n / big)) {
                        dot(x + (k * 6 + bit) * big + dx, y + row * big + dy, c);
                    }
                }
            }
        }
    };
    write(4, 4, title, ground, 1);
    let table = on == Showing::Weather;
    for (k, line) in lines.iter().enumerate() {
        // Twice the size where it goes on.
        let big = if table || line.chars().count() * 12 > WIDE - 8 { 1 } else { 2 };
        write(4, if table { 22 + k * 18 } else { 24 + k * 20 }, line, ink, big);
    }
    if !table {
        for (row, line) in picture(icon).iter().enumerate() {
            for (k, _) in line.bytes().enumerate().filter(|(_, b)| *b == b'#') {
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    dot(WIDE - 36 + k * 2 + dx, TALL - 32 + row * 2 + dy, ink);
                }
            }
        }
    }
    let lit = |c: u32, y: usize| {
        let k = if y % 2 == 0 { 256 } else { 214 };
        [16, 8, 0].map(|s| ((c >> s & 0xff) * k / 256) as u8)
    };
    sheet.iter().enumerate().flat_map(|(n, &c)| { let [r, g, b] = lit(c, n / WIDE); [r, g, b, 255] }).collect()
}

/// Dark while it waits for its part. Then a slow double blink, the way a
/// beacon says it is alive.
fn blink(play: Res<crate::Play>, lamps: Query<&Lamp>, mut materials: ResMut<Assets<StandardMaterial>>, mut last: Local<Option<u8>>) {
    let beat = (play.game.clock / 30.0).rem_euclid(2.4);
    let lit = if play.game.on_air().is_none() { 0 } else if beat < 0.15 || (0.4..0.55).contains(&beat) { 2 } else { 1 };
    if last.replace(lit) == Some(lit) {
        return;
    }
    for lamp in &lamps {
        if let Some(lamp) = materials.get_mut(&lamp.0) {
            lamp.base_color = srgb([0x332c28, 0x2f6b3a, 0xb8ffb0][lit as usize]);
            lamp.emissive = [LinearRgba::BLACK, LinearRgba::rgb(0.05, 0.4, 0.1), LinearRgba::rgb(4.0, 18.0, 5.0)][lit as usize];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tango_core::people::Stage;

    #[test]
    fn every_bulletin_fits_on_the_glass_in_letters_there_are() {
        let mut game = Game::new(42);
        assert_eq!(game.showing(), Showing::Snow);
        let e = tango_core::island::RELAY_ERRAND;
        (game.errands[e].stage, game.errands[e].finished) = (Stage::Done, Some(game.clock));
        let mut seen = Vec::new();
        for _ in 0..40 {
            let on = game.showing();
            let (title, lines) = game.bulletin();
            for line in lines.iter().map(String::as_str).chain([title]) {
                assert!(line.chars().count() <= LETTERS, "{line}");
                let blank = glyph('~');
                assert!(line.to_uppercase().chars().all(|c| c == ' ' || glyph(c) != blank && glyph(c) != glyph(' ')), "{line}");
            }
            assert_eq!(frame(&game, on).len(), WIDE * TALL * 4);
            if !seen.contains(&on) {
                seen.push(on);
            }
            game.clock += 360.0;
        }
        assert!(seen.len() >= 6, "{seen:?}");
    }
}
