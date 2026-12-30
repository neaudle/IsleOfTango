// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What shows on the rover's body of where it has been: mud creeping up
//! the tub from the wheels and pale scrapes where it met a wall. All of it
//! is drawn from the game's own
//! record, so it is the same machine after a save and in every view.

use crate::chassis_view::{LID, SLUNG, UPPER, cowl, flank, tub_front};
use crate::scene::srgb;
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::f32::consts::FRAC_PI_2;
use tango_core::noise::{noise, rand01};
use tango_core::rover::RoverSpec;

const MUD: [f32; 3] = [0.33, 0.27, 0.2];

/// The sheets of mud over the sides of the hull.
#[derive(Component)]
pub struct MudSkin;
/// Where the scrapes hang: its children are redrawn when a new one lands.
#[derive(Component)]
pub struct ScuffRoot;

#[derive(Resource)]
pub struct WearLook {
    mud: Handle<StandardMaterial>,
    tyre: Handle<StandardMaterial>,
    hub: Handle<StandardMaterial>,
    streak: Handle<Mesh>,
    pale: Handle<StandardMaterial>,
    dark: Handle<StandardMaterial>,
}

/// A picture of spatter: how much mud it takes before each speck shows,
/// kept in the alpha so the one sheet fills in from the wheels upward.
fn spatter() -> Image {
    let (w, h) = (96usize, 48usize);
    let mut data = vec![0u8; w * h * 4];
    for row in 0..h {
        for col in 0..w {
            let u = col as f32 / (w - 1) as f32;
            let up = 1.0 - row as f32 / (h - 1) as f32;
            // Thickest behind each wheel, where it is thrown.
            let arch = (-((u - 0.14) / 0.13).powi(2)).exp() + (-((u - 0.86) / 0.13).powi(2)).exp();
            let blotch = noise(u * 9.0, up * 4.5, 77) * 0.22;
            let speck = rand01(col as i32, row as i32, 5) * 0.34;
            let need = (0.04 + up * (0.95 - 0.3 * arch) + blotch + speck - 0.12).clamp(0.03, 1.5);
            let shade = 0.82 + 0.3 * rand01(col as i32 / 2, row as i32 / 2, 9);
            let at = (row * w + col) * 4;
            for c in 0..3 {
                data[at + c] = (MUD[c] * shade * 255.0).clamp(0.0, 255.0) as u8;
            }
            data[at + 3] = ((1.0 - need).clamp(0.0, 1.0) * 255.0) as u8;
        }
    }
    let mut image = Image::new(Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
    image.sampler = ImageSampler::nearest();
    image
}

fn paint(materials: &mut Assets<StandardMaterial>, hex: u32, rough: f32) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial { base_color: srgb(hex), perceptual_roughness: rough, ..default() })
}

/// The materials the wheels wear, so they can dirty without the rest of the rubber doing so.
pub fn wheel_paint(materials: &mut Assets<StandardMaterial>) -> (Handle<StandardMaterial>, Handle<StandardMaterial>) {
    (paint(materials, 0x1b1b1d, 0.95), paint(materials, 0xe6dcc3, 0.6))
}

#[allow(clippy::too_many_arguments)]
pub fn install(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    images: &mut Assets<Image>,
    root: Entity,
    spec: &RoverSpec,
    tyre: Handle<StandardMaterial>,
    hub: Handle<StandardMaterial>,
) {
    let (h, o) = (spec.body_half, spec.body_offset);
    let mud = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(spatter())),
        alpha_mode: AlphaMode::Mask(1.0),
        perceptual_roughness: 0.97,
        ..default()
    });
    // One sheet a hair off whatever catches it: the upper rails, the sides of
    // the cowl, and the battery and the box slung between the wheels.
    let [out, thick, tall] = UPPER;
    let rail = out + thick * 0.5 + 0.0025;
    let y = o.y + h.y - LID - tall * 0.5;
    let front = tub_front(spec);
    let (wide, [fore, aft], side) = (cowl(spec) + 0.0025, SLUNG, flank(spec) + 0.004);
    let nose = front + h.z - 0.05;
    let (up, low) = (o.y + h.y - 0.047, o.y - h.y + 0.068);
    let sheets = [-1.0, 1.0].into_iter().flat_map(|sx| {
        let turn = sx * FRAC_PI_2;
        [
            (h.z - front, tall, Vec3::new(sx * rail, y, (h.z + front) * 0.5), turn),
            (nose, 0.066, Vec3::new(sx * wide, up, front - 0.008 - nose * 0.5), turn),
            (aft - fore - 0.02, 0.09, Vec3::new(sx * side, low, (fore + aft) * 0.5), turn),
        ]
    });
    for (wide, tall, at, turn) in sheets {
        commands.spawn((
            ChildOf(root),
            MudSkin,
            Mesh3d(meshes.add(Rectangle::new(wide, tall))),
            MeshMaterial3d(mud.clone()),
            Transform::from_translation(Vec3::new(o.x, 0.0, o.z) + at).with_rotation(Quat::from_rotation_y(turn)),
            Visibility::Hidden,
        ));
    }
    commands.spawn((ChildOf(root), ScuffRoot, Transform::IDENTITY, Visibility::Visible));

    let streak = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let pale = paint(materials, 0xd6e3da, 0.9);
    let dark = paint(materials, 0x8a8474, 0.9);
    commands.insert_resource(WearLook { mud, tyre, hub, streak, pale, dark });
}

fn towards(from: u32, to: [f32; 3], k: f32) -> Color {
    let c = [(from >> 16) as u8, (from >> 8) as u8, from as u8].map(|c| c as f32 / 255.0);
    Color::srgb(c[0] + (to[0] - c[0]) * k, c[1] + (to[1] - c[1]) * k, c[2] + (to[2] - c[2]) * k)
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, sync.in_set(crate::Stage::Show));
}

/// Draw the rover as worn as the game says it is.
fn sync(
    play: Res<crate::Play>,
    look: Res<WearLook>,
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut skins: Query<&mut Visibility, With<MudSkin>>,
    scuffs: Single<(Entity, Option<&Children>), With<ScuffRoot>>,
    mut last: Local<(f32, usize, f64)>,
) {
    let wear = &play.game.wear;
    // Mud: only touch the materials when there is a visible step to take.
    let rebuilt = look.is_changed();
    if rebuilt || (wear.mud - last.0).abs() > 0.004 || (wear.mud == 0.0) != (last.0 == 0.0) {
        last.0 = wear.mud;
        for mut seen in &mut skins {
            seen.set_if_neq(if wear.mud > 0.02 { Visibility::Inherited } else { Visibility::Hidden });
        }
        if let Some(m) = materials.get_mut(&look.mud) {
            m.alpha_mode = AlphaMode::Mask((1.0 - wear.mud).clamp(0.02, 1.0));
        }
        if let Some(m) = materials.get_mut(&look.tyre) {
            m.base_color = towards(0x1b1b1d, MUD, (wear.mud * 1.6).min(1.0) * 0.75);
        }
        if let Some(m) = materials.get_mut(&look.hub) {
            m.base_color = towards(0xe6dcc3, MUD, (wear.mud * 1.2).min(1.0) * 0.7);
        }
    }
    // Scrapes: drawn again whenever one is added or deepened.
    let sum: f64 = wear.scuffs.iter().map(|s| s.kmh as f64 + s.at[0] as f64).sum();
    if !rebuilt && (wear.scuffs.len(), sum) == (last.1, last.2) {
        return;
    }
    (last.1, last.2) = (wear.scuffs.len(), sum);
    let (root, old) = *scuffs;
    for child in old.into_iter().flatten() {
        commands.entity(*child).despawn();
    }
    let spec = &play.game.rover.spec;
    let (h, o) = (spec.body_half, spec.body_offset);
    for (n, s) in wear.scuffs.iter().enumerate() {
        let at = Vec3::from(s.at);
        let q = at - o;
        // Which face it is on decides which way the streaks lie.
        let (normal, along) = if (h.x - q.x.abs()) < 0.002 {
            (Vec3::X * q.x.signum(), Vec3::Z)
        } else if (h.z - q.z.abs()) < 0.002 {
            (Vec3::Z * q.z.signum(), Vec3::X)
        } else {
            (Vec3::Y * q.y.signum(), Vec3::Z)
        };
        let across = normal.cross(along);
        let on_lid = q.y > h.y - LID;
        let material = if on_lid { &look.dark } else { &look.pale };
        let size = ((s.kmh - 8.0) / 14.0).clamp(0.0, 1.0);
        for k in 0..3 {
            let r = |salt: i32| rand01(n as i32 * 7 + k, salt, 31);
            let len = (0.04 + 0.09 * size) * (0.5 + 0.7 * r(1));
            let tilt = (r(2) - 0.5) * 0.5;
            let dir = (along * tilt.cos() + across * tilt.sin()).normalize();
            let centre = at + normal * 0.0056 + across * ((k as f32 - 1.0) * 0.014 + (r(3) - 0.5) * 0.006) + along * (r(4) - 0.5) * 0.03;
            // Keep it on the panel it belongs to. At the nose what gets
            // hit first is the low bar of the bumper.
            let centre = if normal.z < 0.0 {
                Vec3::new(centre.x.clamp(o.x - 0.1, o.x + 0.1), o.y - h.y - 0.005 + (k as f32 - 1.0) * 0.006, o.z - h.z - 0.0345)
            } else {
                Vec3::new(
                    centre.x.clamp(o.x - h.x - 0.006, o.x + h.x + 0.006),
                    centre.y.clamp(o.y + h.y - LID, o.y + h.y + 0.006),
                    centre.z.clamp(o.z + tub_front(spec) + 0.03, o.z + h.z + 0.006),
                )
            };
            let turn = Quat::from_mat3(&Mat3::from_cols(dir, normal.cross(dir), normal));
            commands.spawn((
                ChildOf(root),
                Mesh3d(look.streak.clone()),
                MeshMaterial3d(material.clone()),
                Transform { translation: centre, rotation: turn, scale: Vec3::new(len, 0.005 + 0.005 * r(5), 0.0016) },
            ));
        }
    }
}
