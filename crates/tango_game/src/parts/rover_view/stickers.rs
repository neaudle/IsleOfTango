// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The stickers people have put on the rover (`tango_core::slates`), where
//! the next one goes, and what is on each. A picture in `assets/stickers` belongs to the
//! house of its name: `rope.png` is Rope House's. A house with none has `house.png`.

use super::{Behind, body::Piece};
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::collections::HashMap;
use tango_core::game::Game;
use tango_core::slates::{Place, place};

macro_rules! stickers {
    ($($name:literal $file:literal,)*) => {
        const PICTURES: &[(&str, &[u8])] = &[$(($name, include_bytes!($file))),*];
    };
}
include!(concat!(env!("OUT_DIR"), "/stickers.rs"));

#[derive(Component)]
pub(super) struct Stuck;

/// What the picture of this house's is called: `keepers` for Keeper's House.
fn file_of(house: &str) -> String {
    let name = house.to_lowercase();
    let name = name.strip_suffix(" house").unwrap_or(&name);
    name.chars().filter(|c| *c != '\'').map(|c| if c.is_alphanumeric() { c } else { '_' }).collect()
}

fn picture(house: &str) -> &'static [u8] {
    let named = |name: &str| PICTURES.iter().find(|p| p.0 == name).map(|p| p.1);
    named(&file_of(house)).or_else(|| named("house")).unwrap_or_default()
}

/// With its smaller copies, so that it does not crawl as the rover jolts.
fn image(png: &[u8]) -> Option<Image> {
    let first = image::load_from_memory_with_format(png, image::ImageFormat::Png).ok()?.to_rgba8();
    let (wide, tall) = first.dimensions();
    let (mut level, mut data, mut levels) = (first, Vec::new(), 0);
    loop {
        data.extend_from_slice(level.as_raw());
        levels += 1;
        let (w, h) = level.dimensions();
        if w.min(h) == 1 {
            break;
        }
        level = image::ImageBuffer::from_fn(w / 2, h / 2, |x, y| {
            let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(i, j)| level.get_pixel(x * 2 + i, y * 2 + j).0.map(f32::from));
            let a: f32 = four.iter().map(|p| p[3]).sum();
            let mix = |k: usize| four.iter().map(|p| p[k] * p[3]).sum::<f32>() / a.max(1.0);
            image::Rgba([mix(0) as u8, mix(1) as u8, mix(2) as u8, (a * 0.25) as u8])
        });
    }
    let size = Extent3d { width: wide, height: tall, depth_or_array_layers: 1 };
    let mut out = Image::new_uninit(size, TextureDimension::D2, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
    out.texture_descriptor.mip_level_count = levels;
    out.data = Some(data);
    out.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { mag_filter: ImageFilterMode::Linear, min_filter: ImageFilterMode::Linear, mipmap_filter: ImageFilterMode::Linear, anisotropy_clamp: 8, ..default() });
    Some(out)
}

/// Its top is to the front on the bed, as whoever is behind it reads it, and up on the side. Each lies a hair over the one before.
fn lies(p: &Place, n: usize) -> Transform {
    let up = if p.out.y > 0.5 { Vec3::NEG_Z } else { Vec3::Y };
    let mut at = Transform::from_translation(p.at + p.out * (0.0022 + n as f32 * 0.00006)).looking_to(-p.out, up);
    at.rotate_axis(Dir3::new(p.out).unwrap_or(Dir3::Y), p.turn);
    at.with_scale(Vec3::splat(p.half * 2.0))
}

/// The houses whose stickers are on it, with the one going on just now.
fn on(game: &Game) -> Vec<usize> {
    game.slates.stuck.iter().map(|s| s.house).chain(game.slates.pressing()).collect()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn sync(
    mut commands: Commands,
    play: Res<crate::Play>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    body: Query<(Entity, &Piece), Without<Behind>>,
    old: Query<Entity, With<Stuck>>,
    mut shown: Local<(Option<Entity>, Vec<usize>)>,
    mut papers: Local<HashMap<usize, Handle<StandardMaterial>>>,
    mut square: Local<Option<Handle<Mesh>>>,
) {
    let game = &play.game;
    let Some(body) = body.iter().find(|(_, piece)| matches!(piece, Piece::Body)).map(|b| b.0) else { return };
    let now = on(game);
    if shown.0 == Some(body) && shown.1 == now {
        return;
    }
    // Off with the lot, and on again: it is seldom, and they go with the bodywork.
    for entity in &old {
        commands.entity(entity).try_despawn();
    }
    let square = square.get_or_insert_with(|| meshes.add(Rectangle::new(1.0, 1.0))).clone();
    let spec = &game.rover.spec;
    for (n, house) in now.iter().enumerate() {
        let paper = papers.entry(*house).or_insert_with(|| {
            let picture = image(picture(game.house_name(*house))).map(|i| images.add(i));
            materials.add(StandardMaterial { base_color_texture: picture, alpha_mode: AlphaMode::Mask(0.5), perceptual_roughness: 0.5, reflectance: 0.3, ..default() })
        });
        let at = lies(&place(spec.body_half, spec.bed_front, n), n);
        commands.spawn((Stuck, Mesh3d(square.clone()), MeshMaterial3d(paper.clone()), at, NotShadowCaster, ChildOf(body)));
    }
    *shown = (Some(body), now);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_house_with_a_name_has_a_sticker_of_its_own() {
        let game = Game::new(42);
        let mut had = std::collections::BTreeSet::new();
        for s in game.slates.all.iter() {
            let name = game.house_name(s.house);
            let file = file_of(name);
            assert!(name.is_empty() || PICTURES.iter().any(|p| p.0 == file), "add assets/stickers/{file}.png for {name}");
            assert!(name.is_empty() || had.insert(file), "two houses called {name}");
        }
        for (name, png) in PICTURES {
            let image = image(png).unwrap_or_else(|| panic!("{name}.png does not open"));
            assert!(image.width() == image.height() && image.width().is_power_of_two(), "{name}.png is {}", image.size());
        }
    }

    #[test]
    fn a_sticker_faces_out_with_its_top_away_from_the_driver() {
        let half = Vec3::new(0.2, 0.11, 0.36);
        for n in 0..57 {
            let p = place(half, 0.13, n);
            let at = lies(&p, n);
            assert!((at.rotation * Vec3::Z).dot(p.out) > 0.99, "{n} faces {}", at.rotation * Vec3::Z);
            let top = at.rotation * Vec3::Y;
            assert!(if p.out.y > 0.5 { -top.z } else { top.y } > 0.9, "the top of {n} is towards {top}");
        }
    }
}
