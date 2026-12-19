//! CC0 textures from Poly Haven (see `assets/LICENSES.md`), laid over the
//! procedural look. Each swap happens only once its file has loaded, so a
//! missing or unreadable asset leaves the generated material as it was.
use bevy::image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;

use crate::terrain::Ground;

#[derive(Resource)]
struct Cc0 {
    grass: Handle<Image>,
    done: bool,
}

pub struct Cc0Plugin;

impl Plugin for Cc0Plugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load).add_systems(Update, apply);
    }
}

fn tiled(server: &AssetServer, path: &'static str) -> Handle<Image> {
    server.load_with_settings(path, |s: &mut ImageLoaderSettings| {
        s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::Repeat,
            address_mode_v: ImageAddressMode::Repeat,
            ..ImageSamplerDescriptor::linear()
        });
    })
}

fn load(mut commands: Commands, server: Res<AssetServer>) {
    commands.insert_resource(Cc0 {
        grass: tiled(&server, "textures/aerial_grass_rock_diff_1k.jpg"),
        done: false,
    });
}

/// Swap the ground's generated detail texture for the photographed one. The
/// vertex colours still carry the biome tint; the texture only adds grain, so
/// the base colour is raised to keep the overall brightness. F9 flips between
/// the photographed and the generated detail.
fn apply(
    cc0: Option<ResMut<Cc0>>,
    server: Res<AssetServer>,
    keys: Res<ButtonInput<KeyCode>>,
    ground: Query<&MeshMaterial3d<StandardMaterial>, With<Ground>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut plain: Local<Option<(Option<Handle<Image>>, Color)>>,
    mut photo: Local<bool>,
) {
    let Some(mut cc0) = cc0 else { return };
    if ground.is_empty() || !server.is_loaded_with_dependencies(&cc0.grass) {
        return;
    }
    let flip = keys.just_pressed(KeyCode::F9);
    if cc0.done && !flip {
        return;
    }
    *photo = !cc0.done || !*photo;
    cc0.done = true;
    for handle in &ground {
        let Some(mat) = materials.get_mut(&handle.0) else {
            continue;
        };
        if plain.is_none() {
            *plain = Some((mat.base_color_texture.clone(), mat.base_color));
        }
        if *photo {
            mat.base_color_texture = Some(cc0.grass.clone());
            mat.base_color = Color::linear_rgb(3.0, 3.0, 3.0);
        } else if let Some((tex, tint)) = plain.as_ref() {
            mat.base_color_texture = tex.clone();
            mat.base_color = *tint;
        }
    }
}
