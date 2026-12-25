//! Each visible tool follows its registry serial through storage and the hand.
use std::collections::HashMap;

use bevy::prelude::*;
use sim_core::Place;

use crate::{
    Feed,
    activity::{Grip, Walking, grip_pose},
    scene::{center, facing},
    storage_scenes,
    style::raw,
};

#[derive(Resource)]
pub struct RegistryModels {
    drill: Vec<PropPart>,
    sledge: Vec<PropPart>,
}

type PropPart = (Mesh3d, MeshMaterial3d<StandardMaterial>, Transform);

#[derive(Component)]
pub struct RegistryProp(u32);

pub fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // +Z points down the barrel. The origin sits inside the pistol grip.
    let block = meshes.add(Cuboid::new(1., 1., 1.));
    let axial = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    let mut part = |mesh, colour, transform| {
        (
            Mesh3d(mesh),
            MeshMaterial3d(materials.add(raw(colour))),
            transform,
        )
    };
    let mut box_part = |colour, at: [f32; 3], size: [f32; 3]| {
        part(
            block.clone(),
            colour,
            Transform::from_translation(at.into()).with_scale(size.into()),
        )
    };
    let mut parts = vec![
        box_part(0xc98738, [0., 0.14, 0.09], [0.21, 0.20, 0.36]),
        box_part(0x3d3530, [0., -0.01, 0.], [0.10, 0.25, 0.12]),
        box_part(0x4a4e4c, [0., -0.14, 0.01], [0.17, 0.09, 0.20]),
        box_part(0xd6ae70, [0., 0.147, -0.10], [0.16, 0.15, 0.08]),
    ];
    parts.extend([
        part(
            meshes.add(Cylinder::new(0.086, 0.12)),
            0x42494a,
            Transform::from_xyz(0., 0.14, 0.31).with_rotation(axial),
        ),
        part(
            meshes.add(Cylinder::new(0.052, 0.27)),
            0xb9c5c6,
            Transform::from_xyz(0., 0.14, 0.49).with_rotation(axial),
        ),
        part(
            meshes.add(Torus::new(0.041, 0.065)),
            0x556666,
            Transform::from_xyz(0., 0.14, 0.62).with_rotation(axial),
        ),
    ]);
    let mut box_part = |colour, at: [f32; 3], size: [f32; 3]| {
        part(
            block.clone(),
            colour,
            Transform::from_translation(at.into()).with_scale(size.into()),
        )
    };
    // The grip sits below the balance point so the steel head reads above the fist.
    let sledge = vec![
        box_part(0xb4814d, [0., 0.12, 0.], [0.08, 0.88, 0.08]),
        box_part(0x555c60, [0., 0.54, 0.], [0.18, 0.17, 0.36]),
    ];
    commands.insert_resource(RegistryModels {
        drill: parts,
        sledge,
    });
}

pub fn update(
    mut commands: Commands,
    server: Res<AssetServer>,
    feed: Res<Feed>,
    walking: Res<Walking>,
    models: Res<RegistryModels>,
    grips: Query<(Entity, &Grip)>,
    mut objects: Query<(
        Entity,
        &RegistryProp,
        &mut Transform,
        &mut Visibility,
        Option<&ChildOf>,
    )>,
) {
    let records: Vec<_> = feed
        .view
        .workshop_drills
        .iter()
        .chain(&feed.view.field_tools)
        .collect();
    let rendered: HashMap<_, _> = objects
        .iter()
        .map(|(entity, prop, _, _, _)| (prop.0, entity))
        .collect();
    for (&serial, &entity) in &rendered {
        if !records.iter().any(|r| r.serial == serial) {
            commands.entity(entity).despawn();
        }
    }
    let sockets: HashMap<_, _> = grips
        .iter()
        .map(|(entity, grip)| (grip.0, entity))
        .collect();
    let now = feed.view.visual_time() as f32;
    let data = &feed.data;
    for (index, record) in records.iter().enumerate() {
        let key = record.item.map(|item| data.items[item].key.as_str());
        let model = match key {
            Some("hand-sledge") => &models.sledge,
            _ => &models.drill,
        };
        let (parent, transform) = match record.place {
            Place::Carried(i) => {
                let pose = &feed.view.poses[i];
                let moving = walking.0.get(i).copied().unwrap_or(false);
                let grip = sockets.get(&i).copied().zip(grip_pose(data, pose, moving));
                match grip.filter(|_| pose.hand_object == Some(record.serial)) {
                    Some((socket, grip)) => (
                        Some(socket),
                        Some(Transform::from_rotation(Quat::from_rotation_x(
                            grip.pitch(now) + if key == Some("hand-sledge") { 0.45 } else { 0. },
                        ))),
                    ),
                    None => (None, None),
                }
            }
            Place::Worn(_) => (None, None),
            Place::Stored(cabinet) => {
                let slot = records[..index]
                    .iter()
                    .filter(|r| r.place == record.place)
                    .count();
                let transform = storage_scenes::cabinet_top(data, cabinet).map(|mut top| {
                    // The cabinet top stands in for its closed interior.
                    top.rotation *= Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
                    top.translation +=
                        top.rotation * Vec3::new((slot as f32 - 0.5) * 0.22, 0.19, -0.25);
                    top
                });
                (None, transform)
            }
            Place::Room(room) => {
                let r = &data.rooms[room];
                let at = center(r) + facing(data, room) * (Vec3::Y * 0.38);
                (
                    None,
                    Some(Transform::from_translation(at).with_rotation(facing(data, room))),
                )
            }
        };
        let visibility = if transform.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        let transform = transform.unwrap_or_default();
        if let Some(&entity) = rendered.get(&record.serial) {
            let Ok((_, _, mut current, mut vis, attached)) = objects.get_mut(entity) else {
                continue;
            };
            current.set_if_neq(transform);
            vis.set_if_neq(visibility);
            if attached.map(ChildOf::parent) != parent {
                if let Some(parent) = parent {
                    commands.entity(entity).insert(ChildOf(parent));
                } else {
                    commands.entity(entity).remove::<ChildOf>();
                }
            }
        } else {
            let mut entity = commands.spawn((RegistryProp(record.serial), transform, visibility));
            if let Some(parent) = parent {
                entity.insert(ChildOf(parent));
            }
            entity.with_children(|tool| {
                if key == Some("stone-chisel") {
                    // The model already uses the socket origin and points its edge along +Z.
                    tool.spawn((
                        SceneRoot(server.load("models/tango/workshop/stone_chisel.glb#Scene0")),
                        Transform::IDENTITY,
                    ));
                } else {
                    for (mesh, material, at) in model {
                        tool.spawn((mesh.clone(), material.clone(), *at));
                    }
                }
            });
        }
    }
}

/// Cancel the entire animated chain below the figure, retaining its heading.
/// Read current locals after animation, before global transform propagation.
pub fn upright<T: Component>(
    chain: &Query<(&Transform, Option<&ChildOf>), Without<T>>,
    mut entity: Entity,
) -> Quat {
    let mut rotation = Quat::IDENTITY;
    while let Ok((local, Some(parent))) = chain.get(entity) {
        rotation = local.rotation * rotation;
        entity = parent.parent();
    }
    rotation.normalize().inverse()
}
