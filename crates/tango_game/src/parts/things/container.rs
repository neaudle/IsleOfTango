// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A shared Blender scene with an individual colour and a moving surface.
use super::*;
use bevy::{gltf::GltfMaterialName, scene::SceneInstanceReady};
use tango_core::cargo::Item;

#[derive(Component, Clone, Copy)]
pub(super) struct Contents {
    index: usize,
    pose: fn(&Item) -> Option<Transform>,
}

pub(super) fn spawn(
    commands: &mut Commands,
    root: Entity,
    model: crate::models::Model,
    index: usize,
    tint: u32,
    pose: fn(&Item) -> Option<Transform>,
) {
    commands.spawn((model, Transform::IDENTITY, ChildOf(root))).observe(
        move |ready: On<SceneInstanceReady>,
              mut commands: Commands,
              children: Query<&Children>,
              names: Query<&Name>,
              finishes: Query<(&GltfMaterialName, &MeshMaterial3d<StandardMaterial>)>,
              mut materials: ResMut<Assets<StandardMaterial>>| {
            let mut dyed: Option<Handle<StandardMaterial>> = None;
            for part in children.iter_descendants(ready.entity) {
                if names.get(part).is_ok_and(|n| n.as_str() == "Contents") {
                    commands.entity(part).insert((Contents { index, pose }, Visibility::Hidden));
                }
                if let Ok((name, original)) = finishes.get(part)
                    && name.0 == "Tint"
                {
                    // The same paint is on the label, the lip and the liquid.
                    let handle = if let Some(existing) = &dyed {
                        existing
                    } else {
                        let Some(mut finish) = materials.get(original).cloned() else { continue };
                        finish.base_color = srgb(tint);
                        dyed.insert(materials.add(finish))
                    };
                    commands.entity(part).insert(MeshMaterial3d(handle.clone()));
                }
            }
        },
    );
}

pub(super) fn fill(play: Res<crate::Play>, mut fills: Query<(&Contents, &mut Transform, &mut Visibility)>) {
    for (contents, mut transform, mut seen) in &mut fills {
        if let Some(pose) = play.game.items.get(contents.index).and_then(contents.pose) {
            transform.settle(pose);
            seen.set_if_neq(Visibility::Inherited);
        } else {
            seen.set_if_neq(Visibility::Hidden);
        }
    }
}

#[test]
fn packed_cargo_has_independent_colours_and_moving_contents() {
    let mut app = App::new();
    app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default(), bevy::scene::ScenePlugin, bevy::mesh::MeshPlugin, bevy::gltf::GltfPlugin::default()))
        .register_type::<MeshMaterial3d<StandardMaterial>>()
        .init_asset::<StandardMaterial>()
        .init_asset::<Image>();
    crate::models::plugin(&mut app);
    app.finish();
    app.cleanup();
    let mut commands = app.world_mut().commands();
    let cargo = [(ItemKind::PaintPot, "paint-pink"), (ItemKind::PaintPot, "paint-blue"), (ItemKind::Basket, "basket-a")];
    let roots = cargo.into_iter().enumerate().map(|(index, (kind, tag))| {
        let root = commands.spawn_empty().id();
        let thing = Thing { index, tag, half: kind.build().0 };
        draw(kind, &mut commands, &mut Assets::default(), &mut Assets::default(), root, &thing);
        root
    }).collect::<Vec<_>>();
    app.world_mut().flush();
    let start = std::time::Instant::now();
    loop {
        app.update();
        let world = app.world_mut();
        if world.query::<&Contents>().iter(world).count() == cargo.len() {
            break;
        }
        assert!(start.elapsed().as_secs() < 5, "missing cargo contents");
        std::thread::yield_now();
    }
    let world = app.world_mut();
    let mut query = world.query::<&Children>();
    let children = query.query(world);
    let materials = world.resource::<Assets<StandardMaterial>>();
    for (index, root) in roots.into_iter().enumerate() {
        let mut colour = None;
        let mut surface = None;
        for part in children.iter_descendants(root) {
            if let Some(fill) = world.get::<Contents>(part) {
                assert_eq!(fill.index, index);
                surface = Some(fill.pose);
            }
            if world.get::<GltfMaterialName>(part).is_some_and(|n| n.0 == "Tint") {
                let handle = world.get::<MeshMaterial3d<StandardMaterial>>(part).unwrap();
                let shade = materials.get(handle).unwrap().base_color;
                assert_eq!(*colour.get_or_insert(shade), shade);
            }
        }
        let pose = surface.unwrap();
        let mut item = Item::at(cargo[index].0, Vec3::ZERO, Quat::IDENTITY);
        assert!(colour.is_some());
        if item.kind == ItemKind::Basket {
            assert!(pose(&item).is_none());
            item.mass += tango_core::berries::HEAPED;
            assert!(pose(&item).unwrap().translation.y > 0.0);
        } else {
            assert_eq!(colour.unwrap(), srgb(tango_core::paint::COLOURS[index]));
            assert!(pose(&item).unwrap().translation.y > 0.0);
            item.mass = 0.5;
            assert!(pose(&item).unwrap().translation.y < 0.0);
        }
    }
}
