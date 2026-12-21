use crate::{Feed, Figure, bridge::Frame, infra::Soup, scene};
use bevy::prelude::*;
use sim_core::{Content, Id, Place};

#[derive(Component)]
pub struct ParcelBox(u32);

pub fn update(
    mut commands: Commands,
    feed: Res<Feed>,
    figures: Query<(&Figure, &Transform), Without<ParcelBox>>,
    mut boxes: Query<(Entity, &ParcelBox, &mut Transform)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut models: Local<Option<([Handle<Mesh>; 3], Handle<StandardMaterial>)>>,
) {
    if boxes.is_empty() && feed.view.parcels.is_empty() {
        return;
    }
    let (models, material) = models.get_or_insert_with(|| {
        let models = [0xa84d37, 0x297e78, 0xd6ae4d].map(|seal| {
            let mut mesh = Soup::default();
            mesh.boxed(
                Vec3::ZERO,
                Vec3::new(0.32, 0.24, 0.29),
                Quat::IDENTITY,
                scene::color(0xb77c4b).to_linear().to_f32_array(),
            );
            mesh.boxed(
                Vec3::new(0., 0.02, 0.),
                Vec3::new(0.055, 0.225, 0.298),
                Quat::IDENTITY,
                scene::color(seal).to_linear().to_f32_array(),
            );
            meshes.add(mesh.mesh())
        });
        (models, materials.add(StandardMaterial::from(Color::WHITE)))
    });
    let at = |parcel: &sim_core::ParcelView| {
        let mut rotation = scene::facing(&feed.data, parcel.home);
        let position = match parcel.place {
            Place::Carried(i) => {
                let (_, tr) = figures.iter().find(|(figure, _)| figure.0 == i)?;
                let slot = feed
                    .view
                    .parcels
                    .iter()
                    .take_while(|p| p.serial != parcel.serial)
                    .filter(|p| p.place == parcel.place)
                    .count();
                rotation = tr.rotation;
                tr.transform_point(Vec3::new(if slot == 0 { -0.38 } else { 0.38 }, 1.25, 0.58))
            }
            Place::Room(room) => {
                let offset = if room == parcel.door {
                    rotation * Vec3::new(1.05, 0., 0.)
                } else {
                    Vec3::X * (parcel.serial % 4) as f32
                };
                if let Some(i) = parcel.carrier {
                    let (_, tr) = figures.iter().find(|(figure, _)| figure.0 == i)?;
                    let slot = feed
                        .view
                        .parcels
                        .iter()
                        .take_while(|p| p.serial != parcel.serial)
                        .filter(|p| p.carrier == Some(i))
                        .count();
                    return Some(
                        Transform::from_translation(tr.transform_point(Vec3::new(
                            if slot == 0 { -0.38 } else { 0.38 },
                            0.24,
                            0.95,
                        )))
                        .with_rotation(tr.rotation),
                    );
                }
                let p = scene::world(feed.data.anchor(room)) + offset;
                let y = crate::terrain::surface(&feed.ground, p.x.into(), p.z.into());
                p.with_y(y as f32 + 0.24)
            }
            Place::Stored(_) | Place::Worn(_) => return None,
        };
        Some(Transform::from_translation(position).with_rotation(rotation))
    };
    for (entity, parcel, mut transform) in &mut boxes {
        let Some(next) = feed
            .view
            .parcels
            .iter()
            .find(|p| p.serial == parcel.0)
            .and_then(at)
        else {
            commands.entity(entity).despawn();
            continue;
        };
        *transform = next;
    }
    for parcel in &feed.view.parcels {
        if boxes.iter().any(|(_, box_, _)| box_.0 == parcel.serial) {
            continue;
        }
        if let Some(transform) = at(parcel) {
            commands.spawn((
                ParcelBox(parcel.serial),
                Mesh3d(models[(parcel.serial % 3) as usize].clone()),
                MeshMaterial3d(material.clone()),
                transform,
            ));
        }
    }
}

pub fn caption(d: &Content, frame: &Frame, who: Id) -> Option<(String, String)> {
    let mut load = frame.parcels.iter().filter(|p| p.carrier == Some(who));
    let next = load.next()?;
    let room = frame.poses[who].room;
    let task = if next.returning {
        format!(
            "bringing parcel #{} back to the depot to try again",
            next.serial
        )
    } else if room == next.door {
        format!(
            "leaving salt parcel #{} at the {} doorstep",
            next.serial, d.rooms[next.home].name
        )
    } else if d.rooms[room].key == "bay-ferry" {
        format!(
            "picking up salt for {} and heading out from the depot",
            d.people[next.recipient].name
        )
    } else {
        format!(
            "taking salt parcel #{} to {} at {}",
            next.serial, d.people[next.recipient].name, d.rooms[next.home].name
        )
    };
    let place = if let Some(other) = load.next() {
        format!(
            "Also carrying parcel #{} for {}",
            other.serial, d.rooms[other.home].name
        )
    } else {
        d.rooms[next.door].name.clone()
    };
    Some((task, place))
}
