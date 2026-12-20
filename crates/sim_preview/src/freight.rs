//! The depot truck and the trolley that takes its load inside the market.
use super::{
    bridge::Feed,
    progress, sample_pose,
    scene::{color, world},
};
use bevy::prelude::*;
use sim_core::{Act, FreightStage, FreightTruck, Id};

#[derive(Component)]
pub(crate) struct Truck;
#[derive(Component)]
pub(crate) struct Trolley;
#[derive(Component)]
pub(crate) struct CrateLoad(usize);

pub(crate) fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let block = meshes.add(Cuboid::default());
    let wheel = meshes.add(Cylinder::new(0.46, 0.33));
    let paint = materials.add(color(0x326866));
    let cream = materials.add(color(0xe7d6a9));
    let glass = materials.add(color(0x354e52));
    let rubber = materials.add(color(0x272a2a));
    let wood = materials.add(color(0xaf7842));
    commands
        .spawn((Truck, Transform::default(), Visibility::Hidden))
        .with_children(|truck| {
            for (pos, size, material) in [
                ([0., 0.72, 0.], [2.1, 0.45, 4.4], &paint),
                ([0., 1.32, 0.9], [2.04, 1.1, 1.8], &paint),
                ([0., 1.92, 0.9], [2.12, 0.16, 1.85], &cream),
                ([0., 1.57, 1.81], [1.7, 0.49, 0.03], &glass),
                ([-1.03, 1.56, 0.9], [0.035, 0.44, 1.3], &glass),
                ([1.03, 1.56, 0.9], [0.035, 0.44, 1.3], &glass),
                ([0., 0.98, -1.06], [2.06, 0.18, 2.15], &wood),
                ([-1.01, 1.08, -1.07], [0.12, 0.37, 2.23], &paint),
                ([1.01, 1.08, -1.07], [0.12, 0.37, 2.23], &paint),
                ([0., 1.08, -2.13], [2., 0.37, 0.13], &paint),
                ([-0.73, 1.1, 1.82], [0.3, 0.22, 0.07], &cream),
                ([0.73, 1.1, 1.82], [0.3, 0.22, 0.07], &cream),
            ] {
                truck.spawn((
                    Mesh3d(block.clone()),
                    MeshMaterial3d(material.clone()),
                    Transform::from_translation(pos.into()).with_scale(size.into()),
                ));
            }
            for x in [-1.04, 1.04] {
                for z in [-1.46, 1.16] {
                    truck.spawn((
                        Mesh3d(wheel.clone()),
                        MeshMaterial3d(rubber.clone()),
                        Transform::from_xyz(x, 0.46, z)
                            .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
                    ));
                }
            }
            for (slot, (x, z)) in [(-0.47, -0.48), (0.47, -0.48), (0., -1.42)]
                .into_iter()
                .enumerate()
            {
                truck.spawn((
                    CrateLoad(slot),
                    Mesh3d(block.clone()),
                    MeshMaterial3d(wood.clone()),
                    Transform::from_xyz(x, 1.39, z).with_scale(Vec3::new(0.8, 0.63, 0.75)),
                    Visibility::Hidden,
                ));
            }
        });
    commands
        .spawn((Trolley, Transform::default(), Visibility::Hidden))
        .with_children(|cart| {
            cart.spawn((
                Mesh3d(block.clone()),
                MeshMaterial3d(paint.clone()),
                Transform::from_xyz(0., 0.22, 0.).with_scale(Vec3::new(0.94, 0.2, 1.15)),
            ));
            for x in [-0.49, 0.49] {
                cart.spawn((
                    Mesh3d(wheel.clone()),
                    MeshMaterial3d(rubber.clone()),
                    Transform::from_xyz(x, 0.18, 0.)
                        .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2))
                        .with_scale(Vec3::splat(0.4)),
                ));
            }
            for slot in 0..3 {
                cart.spawn((
                    CrateLoad(slot),
                    Mesh3d(block.clone()),
                    MeshMaterial3d(wood.clone()),
                    Transform::from_xyz(0., 0.49 + slot as f32 * 0.35, 0.)
                        .with_scale(Vec3::new(0.76, 0.35, 0.68)),
                    Visibility::Hidden,
                ));
            }
        });
}

pub(crate) fn riding(feed: &Feed, i: Id) -> bool {
    feed.view.freight.is_some_and(|truck| {
        truck.driver == Some(i)
            && matches!(
                truck.stage,
                Some(FreightStage::Outbound | FreightStage::Returning)
            )
            && feed.view.poses[i].act == Act::Travel
    })
}

fn road_pose(feed: &Feed, from: Id, to: Id, fraction: f64) -> (Vec3, f64) {
    let (point, heading) = feed.data.leg(from, to).sample(fraction);
    let mut position = world(point);
    position.y = crate::terrain::surface(&feed.ground, point[0], point[1]).max(0.) as f32 + 0.37;
    (position, heading)
}

pub(crate) fn ride_pose(feed: &Feed, i: Id) -> Option<(Vec3, Option<f64>, bool)> {
    if !riding(feed, i) {
        return None;
    }
    let a = &feed.view.poses[i];
    let (at, heading) = road_pose(feed, a.room, a.target, progress(&feed.view, a));
    Some((at, Some(heading), false))
}

pub(crate) fn update(
    feed: Res<Feed>,
    mut trucks: Query<
        (&Children, &mut Transform, &mut Visibility),
        (With<Truck>, Without<Trolley>, Without<CrateLoad>),
    >,
    mut carts: Query<
        (&Children, &mut Transform, &mut Visibility),
        (With<Trolley>, Without<Truck>, Without<CrateLoad>),
    >,
    mut crates: Query<(&CrateLoad, &mut Visibility), (Without<Truck>, Without<Trolley>)>,
) {
    for (children, mut transform, mut visible) in &mut trucks {
        let Some(truck) = feed.view.freight else {
            *visible = Visibility::Hidden;
            continue;
        };
        let (mut at, heading) = truck
            .driver
            .and_then(|i| ride_pose(&feed, i))
            .map(|(at, heading, _)| (at, heading.unwrap_or_default()))
            .unwrap_or_else(|| {
                let leg = (truck.depot, truck.pier);
                let at_pier = truck.stage == Some(FreightStage::AtPier);
                road_pose(&feed, leg.0, leg.1, if at_pier { 1. } else { 0. })
            });
        at.y += 0.01;
        transform.translation = at;
        transform.rotation = Quat::from_rotation_y((std::f64::consts::FRAC_PI_2 - heading) as f32);
        *visible = Visibility::Inherited;
        let units = if truck.stage == Some(FreightStage::Outbound) {
            truck.units
        } else {
            0
        };
        show_load(children, &mut crates, units);
    }
    for (children, mut transform, mut visible) in &mut carts {
        let Some(truck) = feed
            .view
            .freight
            .filter(|truck| truck.stage == Some(FreightStage::AtPier) && truck.units > 0)
        else {
            *visible = Visibility::Hidden;
            continue;
        };
        let Some(i) = truck.driver else { continue };
        let (at, heading, _) = sample_pose(&feed, i);
        let h = heading.unwrap_or_default();
        transform.translation = at + Vec3::new(h.cos() as f32, 0., h.sin() as f32) * 1.15;
        transform.rotation = Quat::from_rotation_y((std::f64::consts::FRAC_PI_2 - h) as f32);
        *visible = Visibility::Inherited;
        show_load(children, &mut crates, truck.units);
    }
}

fn show_load(
    children: &Children,
    crates: &mut Query<(&CrateLoad, &mut Visibility), (Without<Truck>, Without<Trolley>)>,
    units: usize,
) {
    for child in children.iter() {
        if let Ok((slot, mut visible)) = crates.get_mut(child) {
            *visible = if slot.0 < units.div_ceil(4) {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
        }
    }
}

pub(crate) fn caption(
    data: &sim_core::Content,
    frame: &super::bridge::Frame,
    i: Id,
) -> Option<(String, String)> {
    let truck = frame.freight.filter(|t| t.driver == Some(i))?;
    let market = &data.rooms[truck.market].name;
    let pose = &frame.poses[i];
    let task = match truck.stage? {
        FreightStage::Loading => format!("loading salt for the {market}"),
        FreightStage::Outbound => format!("driving {} bags of salt to the {market}", truck.units),
        FreightStage::AtPier if truck.units > 0 => {
            format!(
                "taking {} bags of salt by trolley to the {market}",
                truck.units
            )
        }
        FreightStage::AtPier if pose.act == Act::Wait && pose.room == truck.pier => {
            "waiting to drive the empty truck back to the depot".into()
        }
        FreightStage::AtPier => "walking back to the truck after delivery".into(),
        FreightStage::Returning => format!("driving back empty after delivering to the {market}"),
    };
    Some((task, data.rooms[pose.target].name.clone()))
}

pub(crate) fn capture_stage(truck: FreightTruck, scene: &str) -> bool {
    match (scene, truck.stage) {
        ("loaded", Some(FreightStage::Outbound))
        | ("loading", Some(FreightStage::Loading))
        | ("return", Some(FreightStage::Returning)) => true,
        ("delivered", Some(FreightStage::AtPier)) => truck.units == 0,
        _ => false,
    }
}
