// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Dirt on the walls, as `tango_core::grime` has it: a sheet lying on each
//! side of a house, brown or green where the wall is dirty and clear where
//! it is clean. Only the walls round about have one, and a sheet is painted
//! again only when water or the weather has changed it. Under the bunker's
//! is the old sign.

use crate::roadside::glyph;
use crate::scene::srgb;
use crate::{MainCam, Play};
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::light::NotShadowCaster;
use bevy::math::Vec3Swizzles;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::collections::BTreeMap;
use tango_core::grime::{Coat, Wall, sign, sign_wall, washable};
use tango_core::noise::{noise, rand01};

/// One dot of a sheet, m.
const DOT: f32 = 0.04;
/// Walls nearer than this are given a sheet, and lose it again a little
/// further off, m.
const NEAR: f32 = 110.0;
const FAR: f32 = 125.0;
/// How far off the wall a sheet lies, m. The sign is under it.
const LIFT: f32 = 0.008;
/// One dot of the sign, m.
const FINE: f32 = 0.01125;

struct Sheet {
    entity: Entity,
    image: Handle<Image>,
    material: Handle<StandardMaterial>,
    /// How dirty each dot is before anybody washes it.
    native: Vec<f32>,
    coat: Coat,
    /// The washing it was last painted with.
    rev: Option<u32>,
}

#[derive(Resource, Default)]
struct Sheets(BTreeMap<Wall, Sheet>);

pub fn plugin(app: &mut App) {
    app.init_resource::<Sheets>().add_systems(Startup, hang_sign).add_systems(Update, lay.in_set(crate::Stage::Show));
}

/// Where a spot on a wall is, a little way off it, and the turn that faces
/// a rectangle out of it.
fn on_wall(play: &Play, wall: Wall, at: Vec2, lift: f32) -> Transform {
    let ob = &play.game.world.obstacles[wall.ob];
    let out = ob.dir_to_world(wall.out());
    Transform::from_translation(ob.centre + ob.dir_to_world(wall.local(ob, at)) + out * lift).with_rotation(Quat::from_rotation_y(out.x.atan2(out.z)))
}

/// A picture's left is the viewer's, and a wall is measured the other way
/// about on two of its sides.
fn flip(wall: Wall) -> f32 {
    let right = Vec3::Y.cross(wall.out());
    right.x + right.z
}

fn dots(size: Vec2) -> (usize, usize) {
    ((size.x * 2.0 / DOT).ceil() as usize, (size.y / DOT).ceil() as usize)
}

/// The spot on the wall that a dot is over.
fn spot(k: usize, wide: usize, tall: usize, size: Vec2, flip: f32) -> Vec2 {
    let (u, v) = (((k % wide) as f32 + 0.5) / wide as f32, ((k / wide) as f32 + 0.5) / tall as f32);
    Vec2::new((u * 2.0 - 1.0) * size.x * flip, v * size.y)
}

fn picture(sheet: &Sheet, play: &Play, wall: Wall) -> Image {
    let size = sheet.coat.size;
    let (wide, tall) = dots(size);
    let (flip, seed) = (flip(wall), wall.ob as u32 * 4 + wall.side as u32);
    let washed = play.game.grime.washed(wall);
    let mut data = Vec::with_capacity(sheet.native.len() * 4);
    for (k, native) in sheet.native.iter().enumerate() {
        let at = spot(k, wide, tall, size, flip);
        let left = native * (1.0 - washed.map_or(0.0, |w| w.at(at, size)));
        // Soot under the eaves, earth at the foot, and green in between
        // where it stays damp.
        let low = (at.y / size.y).powi(2);
        let green = noise(at.x / 0.9, at.y / 0.7, seed ^ 0x51) * 0.8;
        let shade = 0.86 + 0.22 * rand01((k % wide) as i32, (k / wide) as i32, seed);
        let ink = Vec3::new(62.0, 58.0, 48.0).lerp(Vec3::new(92.0, 74.0, 50.0), low).lerp(Vec3::new(62.0, 72.0, 40.0), green * (1.0 - low)) * shade;
        // Thick enough to hide the paint, and gritty where it is thin.
        let grit = 0.82 + 0.36 * rand01((k % wide) as i32, (k / wide) as i32, seed ^ 0x77);
        let thick = 1.0 - (1.0 - left.clamp(0.0, 1.0)).powf(1.9);
        data.extend([ink.x as u8, ink.y as u8, ink.z as u8, ((thick * grit).min(1.0) * 242.0) as u8]);
    }
    let mut image = Image::new(Extent3d { width: wide as u32, height: tall as u32, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
    image.sampler = ImageSampler::linear();
    image
}

fn lay(
    mut commands: Commands,
    play: Res<Play>,
    cam: Single<&Transform, With<MainCam>>,
    mut sheets: ResMut<Sheets>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let world = &play.game.world;
    let eye = cam.translation;
    let off = |wall: &Wall| world.obstacles.get(wall.ob).map_or(f32::MAX, |ob| ob.centre.xz().distance(eye.xz()));
    sheets.0.retain(|wall, sheet| {
        let keep = off(wall) < FAR;
        if !keep {
            commands.entity(sheet.entity).despawn();
        }
        keep
    });
    for (wall, sheet) in &mut sheets.0 {
        let rev = play.game.grime.washed(*wall).map(|w| w.rev);
        if rev != sheet.rev {
            sheet.rev = rev;
            let _ = images.insert(&sheet.image, picture(sheet, &play, *wall));
            // Only a changed material looks at its picture again.
            let _ = materials.get_mut(&sheet.material);
        }
    }
    // One new one at a time, the nearest first.
    let next = (0..world.obstacles.len())
        .filter(|ob| washable(&world.obstacles[*ob]))
        .flat_map(|ob| (0..4).map(move |side| Wall { ob, side }))
        .filter(|wall| off(wall) < NEAR && !sheets.0.contains_key(wall))
        .min_by(|a, b| off(a).total_cmp(&off(b)));
    let Some(wall) = next else { return };
    let Some(coat) = Coat::of(world, wall) else { return };
    let size = coat.size;
    let (wide, tall) = dots(size);
    let native = (0..wide * tall).map(|k| coat.at(spot(k, wide, tall, size, flip(wall)))).collect();
    let mut sheet = Sheet { entity: Entity::PLACEHOLDER, image: Handle::default(), material: Handle::default(), native, coat, rev: play.game.grime.washed(wall).map(|w| w.rev) };
    sheet.image = images.add(picture(&sheet, &play, wall));
    sheet.material = materials.add(StandardMaterial { base_color_texture: Some(sheet.image.clone()), alpha_mode: AlphaMode::Blend, perceptual_roughness: 1.0, reflectance: 0.05, depth_bias: 20.0, ..default() });
    let place = on_wall(&play, wall, Vec2::new(0.0, size.y * 0.5), LIFT);
    sheet.entity = commands.spawn((Mesh3d(meshes.add(Rectangle::new(size.x * 2.0, size.y))), MeshMaterial3d(sheet.material.clone()), place, NotShadowCaster)).id();
    sheets.0.insert(wall, sheet);
}

/// What somebody painted on the bunker: a mountain with a hole in the top
/// and steam coming out of it, its name, and which way to walk.
fn hang_sign(mut commands: Commands, play: Res<Play>, mut meshes: ResMut<Assets<Mesh>>, mut images: ResMut<Assets<Image>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let Some(wall) = sign_wall(&play.game.world) else { return };
    let (middle, half) = sign();
    let (wide, tall) = ((half.x * 2.0 / FINE).round() as i32, (half.y * 2.0 / FINE).round() as i32);
    let mut data = Vec::with_capacity((wide * tall * 4) as usize);
    let letter = |x: i32, y: i32| {
        // Two rows, twice the size of the road signs' own dots.
        ["THE", "KETTLE"].iter().enumerate().any(|(row, word)| {
            let (gx, gy) = (x - 72, y - 8 - row as i32 * 18);
            let k = gx.div_euclid(12);
            (0..14).contains(&gy) && gx >= 0 && gx % 12 < 10 && word.chars().nth(k as usize).is_some_and(|c| glyph(c)[gy as usize / 2] >> (4 - gx % 12 / 2) & 1 == 1)
        })
    };
    for y in 0..tall {
        for x in 0..wide {
            let (fx, fy) = (x as f32, y as f32);
            let (dx, up) = ((fx - 35.0).abs(), 55.0 - fy);
            let steam = (0..3).any(|k| {
                let k = k as f32;
                Vec2::new(fx - 35.0 - 3.0 * k, fy - 17.0 + 5.0 * k).length() < 3.0 + 1.3 * k
            });
            let arrow = ((74..128).contains(&x) && (50..55).contains(&y)) || (128..142).contains(&x) && (fy - 52.5).abs() < (142.0 - fx) * 0.65;
            let border = x < 2 || y < 2 || x >= wide - 2 || y >= tall - 2;
            let ink = if border || arrow || letter(x, y) {
                [0xa8, 0x2f, 0x22]
            } else if (0.0..32.0).contains(&up) && dx < 7.0 + (32.0 - up) * 0.72 {
                if up > 24.0 && dx < 6.0 { [0xe8, 0x8a, 0x2c] } else { [0x3c, 0x4a, 0x55] }
            } else if steam {
                [0x7f, 0xa9, 0xb8]
            } else {
                [0xe6, 0xdc, 0xbc]
            };
            // Paint this old has come away in places.
            let gone = noise(fx / 9.0, fy / 7.0, 91) * 0.7 + rand01(x, y, 92) * 0.3 > 0.8;
            data.extend([ink[0], ink[1], ink[2], if gone { 70 } else { 235 }]);
        }
    }
    let mut image = Image::new(Extent3d { width: wide as u32, height: tall as u32, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
    image.sampler = ImageSampler::linear();
    let material = materials.add(StandardMaterial { base_color: srgb(0xffffff), base_color_texture: Some(images.add(image)), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.95, reflectance: 0.1, ..default() });
    commands.spawn((Mesh3d(meshes.add(Rectangle::new(half.x * 2.0, half.y * 2.0))), MeshMaterial3d(material), on_wall(&play, wall, middle, LIFT * 0.5), NotShadowCaster));
}
