use super::{
    bridge::Feed,
    ground_walker, progress,
    scene::{color, world},
};
use bevy::prelude::*;
use sim_core::{Id, RoadRideKind};

#[derive(Component)]
pub(crate) struct SharedRide(usize);

#[derive(Component)]
pub(crate) struct RackLoad;

pub(crate) fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
) {
    let block = meshes.add(Cuboid::default());
    let wheel = meshes.add(Cylinder::new(0.38, 0.23));
    let rubber = materials.add(color(0x22282c));
    let atv = materials.add(color(0xcc5924));
    let bike = materials.add(color(0x218bb0));
    let cargo = materials.add(color(0xc6a368));
    for (slot, ride) in feed.view.road_rides.iter().enumerate() {
        let quad = ride.kind == RoadRideKind::Atv;
        let paint = if quad { &atv } else { &bike };
        commands
            .spawn((SharedRide(slot), Transform::default(), Visibility::Hidden))
            .with_children(|vehicle| {
                for z in [-0.77, 0.77] {
                    for &x in if quad { &[-0.66, 0.66][..] } else { &[0.][..] } {
                        vehicle.spawn((
                            Mesh3d(wheel.clone()),
                            MeshMaterial3d(rubber.clone()),
                            Transform::from_xyz(x, 0.38, z)
                                .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
                        ));
                    }
                }
                for (at, scale, material) in [
                    (
                        Vec3::new(0., 0.67, 0.),
                        Vec3::new(if quad { 1.48 } else { 0.42 }, 0.3, 1.45),
                        paint,
                    ),
                    (
                        Vec3::new(0., 0.88, -0.19),
                        Vec3::new(0.36, 0.15, 0.67),
                        &rubber,
                    ),
                    (
                        Vec3::new(0., 1.04, 0.52),
                        Vec3::new(0.76, 0.09, 0.12),
                        &rubber,
                    ),
                ] {
                    vehicle.spawn((
                        Mesh3d(block.clone()),
                        MeshMaterial3d(material.clone()),
                        Transform::from_translation(at).with_scale(scale),
                    ));
                }
                if quad {
                    vehicle.spawn((
                        RackLoad,
                        Mesh3d(block.clone()),
                        MeshMaterial3d(cargo.clone()),
                        Transform::from_xyz(0., 1., -0.73).with_scale(Vec3::new(0.72, 0.4, 0.44)),
                        Visibility::Hidden,
                    ));
                }
            });
    }
}

pub(crate) fn rider(feed: &Feed, i: Id) -> Option<(Vec3, f64, f32)> {
    let (slot, ride) = feed
        .view
        .road_rides
        .iter()
        .copied()
        .enumerate()
        .find(|(_, ride)| ride.rider == Some(i))?;
    let a = &feed.view.poses[i];
    let (_, heading, person, seated) = ride.pose(
        &feed.data,
        slot,
        a.target,
        progress(&feed.view, a),
        (a.end - a.start) as f64,
    );
    Some((ground_walker(feed, world(person)), heading, seated as f32))
}

pub(crate) fn update(
    feed: Res<Feed>,
    mut vehicles: Query<
        (&SharedRide, &mut Transform, &mut Visibility, &Children),
        Without<RackLoad>,
    >,
    mut racks: Query<&mut Visibility, With<RackLoad>>,
) {
    for (SharedRide(slot), mut tr, mut visibility, children) in &mut vehicles {
        let Some(&ride) = feed.view.road_rides.get(*slot) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        let (point, heading) = if let Some(i) = ride.rider {
            let a = &feed.view.poses[i];
            let (position, heading, _, _) = ride.pose(
                &feed.data,
                *slot,
                a.target,
                progress(&feed.view, a),
                (a.end - a.start) as f64,
            );
            (position, heading)
        } else {
            (ride.bay(&feed.data, *slot, ride.parked), 0.)
        };
        tr.translation = ground_walker(&feed, world(point));
        tr.rotation = Quat::from_rotation_y((std::f64::consts::FRAC_PI_2 - heading) as f32);
        *visibility = Visibility::Inherited;
        for child in children.iter() {
            if let Ok(mut rack) = racks.get_mut(child) {
                *rack = if ride.loaded {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
        }
    }
}
