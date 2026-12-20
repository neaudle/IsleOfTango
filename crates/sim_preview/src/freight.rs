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

/// Top of the authored truck's bed floor, where the cargo crates rest.
const BED_FLOOR: f32 = 1.06;
/// One cargo crate: width, height and length in metres.
const CRATE: Vec3 = Vec3::new(0.8, 0.63, 0.75);
/// Crate centres (x, z) on the bed: two behind the headboard, one behind them.
const CRATE_SLOTS: [(f32, f32); 3] = [(-0.47, -0.48), (0.47, -0.48), (0., -1.42)];

pub(crate) fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    server: Res<AssetServer>,
) {
    let block = meshes.add(Cuboid::default());
    let wheel = meshes.add(Cylinder::new(0.46, 0.33));
    let paint = materials.add(color(0x326866));
    let rubber = materials.add(color(0x272a2a));
    let wood = materials.add(color(0xaf7842));
    // The authored truck (scripts/blender-depot-truck.py) is in metres with its
    // origin on the road and the cab facing +Z; its open bed floor is at
    // 1.06 m, under the cargo crates below.
    let model = server.load("models/tango/harbor/depot_truck.glb#Scene0");
    commands
        .spawn((Truck, Transform::default(), Visibility::Hidden))
        .with_children(|truck| {
            truck.spawn((SceneRoot(model), Transform::default()));
            for (slot, (x, z)) in CRATE_SLOTS.into_iter().enumerate() {
                truck.spawn((
                    CrateLoad(slot),
                    Mesh3d(block.clone()),
                    MeshMaterial3d(wood.clone()),
                    Transform::from_xyz(x, BED_FLOOR + CRATE.y / 2., z).with_scale(CRATE),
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The crates stand on the 1.06 m bed floor (see `build`), clear of each
    /// other and inside the bed's empty interior (|x| < 0.95, -2.10 < z < -0.03, scripts/blender-depot-truck.py).
    #[test]
    fn crates_sit_on_the_depot_truck_bed() {
        for (x, z) in CRATE_SLOTS {
            // The lids show over the 1.46 m rail cappings at play zoom.
            assert!(BED_FLOOR + CRATE.y > 1.46 + 0.2);
            assert!(
                x.abs() + CRATE.x / 2. < 0.95,
                "crate at x {x} pokes through a rail"
            );
            assert!(z - CRATE.z / 2. > -2.10 && z + CRATE.z / 2. < -0.03);
        }
        for (i, a) in CRATE_SLOTS.iter().enumerate() {
            for b in &CRATE_SLOTS[i + 1..] {
                let apart = (a.0 - b.0).abs() >= CRATE.x || (a.1 - b.1).abs() >= CRATE.z;
                assert!(apart, "crates {a:?} and {b:?} overlap");
            }
        }
    }
}
