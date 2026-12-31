// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The name on whatever one household has sent another (`tango_core::gifts`):
//! a big card label up on a wire, turning on it to whoever is looking. The
//! same name is over the door of the house it is for.

use crate::Play;
use crate::rest::Settle;
use crate::roadside::{face, glyph};
use crate::scene::{paint, part};
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::collections::HashMap;

const CARD: [u8; 3] = [0xf3, 0xe6, 0xc4];
const EDGE: [u8; 3] = [0xc8, 0x43, 0x2f];
const INK: [u8; 3] = [0x23, 0x26, 0x2b];
/// Metres of card per dot of a letter, and points in the picture per dot.
const DOT: f32 = 0.0058;
const FINE: u32 = 4;
/// Dots of card round the letters, and from the top of one line to the next.
const MARGIN: u32 = 4;
const LINE: u32 = 9;
/// How long the wire is, m.
const WIRE: f32 = 0.09;

/// The label on this thing.
#[derive(Component)]
struct Label {
    item: usize,
    to: usize,
    /// Which way it has turned, and how far it is blown over.
    yaw: f32,
    sway: Vec2,
    was: Vec3,
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (write, hang).chain().in_set(crate::Stage::Show));
}

/// How many dots across and down a card with this on it is.
fn measure(lines: &[&str]) -> (u32, u32) {
    let longest = lines.iter().map(|l| l.chars().count() as u32).max().unwrap_or(1);
    (longest * 6 - 1 + MARGIN * 2, lines.len() as u32 * LINE - 2 + MARGIN * 2)
}

fn card(lines: &[&str]) -> Image {
    let (wide, tall) = measure(lines);
    let inked = |x: u32, y: u32| {
        let (Some(y), line) = (y.checked_sub(MARGIN), (y.saturating_sub(MARGIN) / LINE) as usize) else { return false };
        let Some(text) = lines.get(line) else { return false };
        // Each line in the middle.
        let start = (wide - (text.chars().count() as u32 * 6 - 1)) / 2;
        let (Some(x), row) = (x.checked_sub(start), (y % LINE) as usize) else { return false };
        row < 7 && x % 6 < 5 && text.chars().nth((x / 6) as usize).is_some_and(|c| glyph(c)[row] >> (4 - x % 6) & 1 == 1)
    };
    let mut data = Vec::with_capacity((wide * tall * FINE * FINE * 4) as usize);
    for y in 0..tall * FINE {
        for x in 0..wide * FINE {
            let (dx, dy) = (x / FINE, y / FINE);
            let rim = dx == 0 || dy == 0 || dx == wide - 1 || dy == tall - 1;
            let [r, g, b] = if rim { EDGE } else if inked(dx, dy) { INK } else { CARD };
            data.extend([r, g, b, 255]);
        }
    }
    let size = Extent3d { width: wide * FINE, height: tall * FINE, depth_or_array_layers: 1 };
    Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}

/// A label to everything that has been sent, and none left when it is there.
fn write(
    mut commands: Commands,
    play: Res<Play>,
    labels: Query<(Entity, &Label)>,
    mut cards: Local<HashMap<usize, (Handle<Mesh>, Handle<StandardMaterial>)>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let game = &play.game;
    for (entity, label) in &labels {
        if game.gifts.of(label.item).is_none_or(|g| g.to != label.to) {
            commands.entity(entity).despawn();
        }
    }
    for gift in &game.gifts.all {
        if labels.iter().any(|(_, l)| l.item == gift.item && l.to == gift.to) {
            continue;
        }
        let name = game.house_name(gift.to).to_uppercase();
        let lines: Vec<&str> = name.split(' ').collect();
        let (wide, tall) = measure(&lines);
        let (w, h) = (wide as f32 * DOT, tall as f32 * DOT);
        let (mesh, material) = cards
            .entry(gift.to)
            .or_insert_with(|| {
                let look = StandardMaterial { base_color_texture: Some(images.add(card(&lines))), perceptual_roughness: 0.95, cull_mode: None, double_sided: true, ..default() };
                (meshes.add(face(-w * 0.5, w * 0.5, h, 0.0, false)), materials.add(look))
            })
            .clone();
        let root = commands.spawn((Label { item: gift.item, to: gift.to, yaw: 0.0, sway: Vec2::ZERO, was: Vec3::ZERO }, Transform::default(), Visibility::Visible)).id();
        commands.spawn((Mesh3d(mesh), MeshMaterial3d(material), Transform::from_xyz(0.0, WIRE + h * 0.5, 0.0), ChildOf(root)));
        let wire = paint(&mut materials, 0x3a3d40, 0.5);
        part(&mut commands, &mut meshes, root, Mesh::from(Cuboid::new(0.005, WIRE + 0.02, 0.005)), wire, Transform::from_xyz(0.0, WIRE * 0.5, -0.002));
    }
}

/// It stands up out of the thing, whichever way up that is, and leans with the wind and the going.
fn hang(play: Res<Play>, mut labels: Query<(&mut Label, &mut Transform)>) {
    let dt = play.fixed_dt.unwrap_or(play.frame_dt).min(0.1);
    let game = &play.game;
    for (mut label, mut t) in &mut labels {
        let Some(it) = game.items.get(label.item) else { continue };
        let (at, rot) = if it.carried || it.asleep { (game.shown(it.pos, Vec3::ZERO), it.rot) } else { game.shown_pose(it.pos, it.rot, it.vel, it.ang) };
        // As far up as its top is, on whichever side that has ended.
        let up = (rot.inverse() * Vec3::Y).abs().dot(it.half);
        let to = play.view.0 - at;
        let turn = tango_core::chase::wrap(to.x.atan2(to.z) - label.yaw);
        let new = label.was == Vec3::ZERO;
        label.yaw += turn * if new { 1.0 } else { 1.0 - (-6.0 * dt).exp() };
        let speed = if new || dt <= 0.0 { Vec3::ZERO } else { ((at - label.was) / dt).clamp_length_max(12.0) };
        label.was = at;
        let blown = (game.sky.wind * 0.012 - speed.xz() * 0.035).clamp_length_max(0.4);
        label.sway = label.sway.lerp(blown, 1.0 - (-5.0 * dt).exp());
        let lean = Quat::from_rotation_arc(Vec3::Y, Vec3::new(label.sway.x, 1.0, label.sway.y).normalize());
        t.settle(Transform::from_translation(at + Vec3::Y * up).with_rotation(lean * Quat::from_rotation_y(label.yaw)));
    }
}
