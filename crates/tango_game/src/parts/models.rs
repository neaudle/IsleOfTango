// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A model lives on an ordinary game entity. Bevy owns the scene below it,
//! including the transforms, meshes and materials shared by its instances.
use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::prelude::*;
use bevy::mesh::morph::MorphWeights;
use std::path::Path;

#[derive(Component, Clone, Copy)]
pub struct Model {
    pub name: &'static str,
    pub bytes: &'static [u8],
}

/// Declare the file beside its use. Missing exports fail at compile time.
macro_rules! model {
    ($file:literal) => {
        $crate::models::Model {
            name: $file,
            bytes: include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/models/", $file)),
        }
    };
}
pub(crate) use model;

pub fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, instantiate);
}

// Keep shipped builds self-contained. Artists can substitute individual
// exports on launch without compiling Rust or editing a shipped asset.
fn register(registry: &EmbeddedAssetRegistry, model: Model) {
    let name = Path::new(model.name);
    if let Some((path, bytes)) = model.preview() {
        registry.insert_asset(path, name, bytes);
    } else {
        registry.insert_asset(name.into(), name, model.bytes);
    }
}

impl Model {
    pub fn preview(self) -> Option<(std::path::PathBuf, Vec<u8>)> {
        let name = Path::new(self.name);
        if let Some(dir) = std::env::var_os("TANGO_MODELS") {
            let path = Path::new(&dir).join(name);
            match std::fs::read(&path) {
                Ok(bytes) => {
                    info!("Previewing {}", path.display());
                    return Some((path, bytes));
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => warn!("Cannot preview {}: {e}", path.display()),
            }
        }
        None
    }
}

fn instantiate(
    mut commands: Commands,
    assets: Res<AssetServer>,
    registry: Res<EmbeddedAssetRegistry>,
    new: Query<(Entity, &Model), Changed<Model>>,
    mut registered: Local<std::collections::HashSet<&'static str>>,
) {
    for (entity, model) in &new {
        if registered.insert(model.name) {
            register(&registry, *model);
        }
        let scene = GltfAssetLabel::Scene(0).from_asset(format!("embedded://{}", model.name));
        commands.entity(entity).insert(SceneRoot(assets.load(scene)));
    }
}

/// Drive Blender shape keys by name across meshes with different key orders.
/// Leave unrelated keys and unchanged components alone.
pub fn shape_keys(meshes: &Assets<Mesh>, mut shape: Mut<MorphWeights>, values: &[(&str, f32)]) {
    let Some(names) = shape.first_mesh().and_then(|mesh| meshes.get(mesh)).and_then(Mesh::morph_target_names) else {
        return;
    };
    for (name, value) in values {
        if let Some(i) = names.iter().position(|n| n == name)
            && shape.weights().get(i).is_some_and(|old| old != value)
        {
            shape.weights_mut()[i] = *value;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_can_be_loaded_again_after_bodywork_is_replaced() {
        // Read the actual GLB through the game's loader without a GPU.
        let mut app = App::new();
        app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default(), bevy::mesh::MeshPlugin, bevy::gltf::GltfPlugin::default()))
            .init_asset::<Scene>()
            .init_asset::<StandardMaterial>()
            .init_asset::<Image>();
        plugin(&mut app);
        app.finish();
        app.cleanup();

        for _ in 0..2 {
            let chassis = app.world_mut().spawn_empty().id();
            let panel = app.world_mut().spawn((model!("gull.glb"), ChildOf(chassis))).id();
            let start = std::time::Instant::now();
            loop {
                app.update();
                let handle = app.world().get::<SceneRoot>(panel).unwrap().0.clone();
                let mut scenes = app.world_mut().resource_mut::<Assets<Scene>>();
                if let Some(scene) = scenes.get_mut(&handle) {
                    let world = &mut scene.world;
                    assert!(world.query::<(&Mesh3d, &MeshMaterial3d<StandardMaterial>)>().iter(world).next().is_some());
                    break;
                }
                assert!(start.elapsed().as_secs() < 5, "panel failed to load");
                std::thread::yield_now();
            }
            app.world_mut().despawn(chassis);
            assert!(app.world().get_entity(panel).is_err());
        }
    }
}
