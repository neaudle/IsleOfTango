use super::{
    bridge::Feed,
    ground_walker, progress,
    scene::{color, world},
};
use bevy::prelude::*;
use sim_core::{Id, RidePhase, RiderPose, RoadRideKind};

/// Relay Yard's hand-crank petrol dispenser, scripts/blender-relay-yard-petrol-dispenser.py.
const DISPENSER: &str = "models/tango/transport/relay_yard_petrol_dispenser.glb#Scene0";

/// The yard's one shared fuel stop, where the kernel's top-ups happen.
#[derive(Component)]
pub(crate) struct FuelPump;

#[derive(Component)]
pub(crate) struct SharedRide(usize);

#[derive(Component)]
pub(crate) struct RackLoad;

pub(crate) fn build(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    feed: Res<Feed>,
) {
    if let Some(stop) = sim_core::fuel_stop(&feed.data) {
        // The model's dial faces +Z; turn it to face the machine's bay.
        commands.spawn((
            FuelPump,
            SceneRoot(server.load(DISPENSER)),
            Transform::from_translation(ground_walker(&feed, world(stop.pump))).with_rotation(
                Quat::from_rotation_y((std::f64::consts::FRAC_PI_2 - stop.pump_facing) as f32),
            ),
        ));
    }
    let block = meshes.add(Cuboid::default());
    let cargo = materials.add(color(0xc6a368));
    for (slot, ride) in feed.view.road_rides.iter().enumerate() {
        let quad = ride.kind == RoadRideKind::Atv;
        let model = if quad {
            "models/tango/transport/cargo_quad.glb#Scene0"
        } else {
            "models/tango/transport/trail_bike.glb#Scene0"
        };
        commands
            .spawn((SharedRide(slot), Transform::default(), Visibility::Hidden))
            .with_children(|vehicle| {
                vehicle.spawn((SceneRoot(server.load(model)), Transform::default()));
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

fn rider_pose(feed: &Feed, i: Id) -> Option<RiderPose> {
    let (slot, ride) = feed
        .view
        .road_rides
        .iter()
        .copied()
        .enumerate()
        .find(|(_, ride)| ride.rider == Some(i))?;
    let a = &feed.view.poses[i];
    Some(ride.rider_pose(
        &feed.data,
        slot,
        a.target,
        progress(&feed.view, a),
        (a.end - a.start) as f64,
    ))
}

/// Where a road rider stands or sits, the way they face, how far onto the
/// seat they are, and whether their feet are walking.
pub(crate) fn rider(feed: &Feed, i: Id) -> Option<(Vec3, f64, f32, bool)> {
    let pose = rider_pose(feed, i)?;
    let walking = matches!(pose.phase, RidePhase::Walking | RidePhase::Wheeling);
    Some((
        crate::roadbed::stand(feed, ground_walker(feed, world(pose.person))),
        pose.facing,
        pose.seated as f32,
        walking,
    ))
}

/// The rider's phase and how far through it they are, for arms and legs.
pub(crate) fn rider_phase(feed: &Feed, i: Id) -> Option<(RidePhase, f32)> {
    rider_pose(feed, i).map(|pose| (pose.phase, pose.phase_t as f32))
}

/// Arm pitch for a road rider; `None` lets ordinary walking arms swing.
pub(crate) fn arm(phase: RidePhase, t: f32, side: f32, now: f32) -> Option<f32> {
    let right = side > 0.;
    Some(match phase {
        RidePhase::Walking => return None,
        // Hands find the grips as the body settles, and leave them last.
        RidePhase::Mounting | RidePhase::Dismounting => {
            let reach = if right { t } else { (t * 1.6).min(1.) };
            -0.15 - 0.85 * reach
        }
        RidePhase::Riding | RidePhase::Wheeling => -1.0,
        // The right hand turns the crank; the left holds the nozzle in the
        // tank, lifting it from the holster first and back at the end.
        RidePhase::Fueling if right => {
            let lift = (t / 0.08).min(1.) * ((1. - t) / 0.08).min(1.);
            -0.4 - 0.65 * lift + 0.45 * lift * (now * 6.5).sin()
        }
        RidePhase::Fueling => -0.75 - 0.2 * (t * 12.).min(1.),
    })
}

/// Leg pitch for a road rider; the right leg swings over the seat.
pub(crate) fn leg(phase: RidePhase, seated: f32, side: f32) -> f32 {
    let base = -1.1 * seated;
    match phase {
        RidePhase::Mounting | RidePhase::Dismounting if side > 0. => {
            base - 1.3 * (std::f32::consts::PI * seated).sin()
        }
        _ => base,
    }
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
        let (point, heading) = if let Some(pose) = ride.rider.and_then(|i| rider_pose(&feed, i)) {
            (pose.vehicle, pose.heading)
        } else {
            ride.bay(&feed.data, *slot, ride.parked)
        };
        tr.translation = crate::roadbed::stand(&feed, ground_walker(&feed, world(point)));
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
