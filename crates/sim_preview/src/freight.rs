//! The depot's two vehicles, the roads they serve and the trolley that takes a
//! load inside the market.
//!
//! Each shop's road has its own colour: studs along the road glow while a
//! vehicle is serving that shop, and a flag stands at the road's stop while
//! the shop is still waiting. Crates on a vehicle take the colour of the shop
//! they are for, so a shared load shows both shops' crates.
use super::{
    bridge::{Feed, Frame},
    progress, sample_pose,
    scene::{color, world},
};
use bevy::prelude::*;
use sim_core::{Act, FreightRoute, FreightStage, FreightTruck, Id, RoadRecovery, Vehicle};

#[derive(Component)]
pub(crate) struct Truck(Vehicle);
#[derive(Component)]
pub(crate) struct StallLamp;
#[derive(Component)]
pub(crate) struct Trolley;
/// The load for a missed market delivery when it comes by hand.
#[derive(Component)]
pub(crate) struct SaltHandLoad;
/// One crate place on a vehicle, in one shop's colour.
#[derive(Component)]
pub(crate) struct CrateLoad {
    slot: usize,
    route: usize,
}
#[derive(Component)]
pub(crate) struct RouteStud {
    route: usize,
    lit: Handle<StandardMaterial>,
    dim: Handle<StandardMaterial>,
}
#[derive(Component)]
pub(crate) struct RouteFlag(usize);

/// Top of the authored truck's bed floor, where the cargo crates rest.
const BED_FLOOR: f32 = 1.06;
/// Top of the utility cart's flat bed.
const CART_FLOOR: f32 = 0.62;
/// One cargo crate: width, height and length in metres.
const CRATE: Vec3 = Vec3::new(0.8, 0.63, 0.75);
/// Bags of salt in one crate.
const BAGS_PER_CRATE: usize = 4;
const FISH_SLOTS: usize = 8;
const FISH_CRATE: Vec3 = Vec3::new(0.48, 0.56, 0.40);
const FISH_CARGO: &str = "crates of smoked fish";
/// Crate centres (x, z) on the truck bed: two behind the headboard, two behind them.
const CRATE_SLOTS: [(f32, f32); 4] = [(-0.47, -0.48), (0.47, -0.48), (-0.47, -1.42), (0.47, -1.42)];
/// Crate centres (x, z) on the cart's bed, behind the seat.
const CART_SLOTS: [(f32, f32); 2] = [(0., -0.15), (0., -1.0)];
/// Road colours: the quay road to the market, then the shed lane.
const ROUTE_COLORS: [u32; 2] = [0xd98a2b, 0x2b9e8f];
/// Studs drawn along each road from the depot to its stop.
const STUDS: usize = 9;
/// How far the cart parks beside the truck at the depot, in metres.
const DEPOT_BAY: f32 = 3.4;

fn route_color(route: usize) -> u32 {
    ROUTE_COLORS[route.min(ROUTE_COLORS.len() - 1)]
}

fn slots(vehicle: Vehicle) -> &'static [(f32, f32)] {
    match vehicle {
        Vehicle::Truck => &CRATE_SLOTS,
        Vehicle::Cart => &CART_SLOTS,
    }
}

fn floor(vehicle: Vehicle) -> f32 {
    match vehicle {
        Vehicle::Truck => BED_FLOOR,
        Vehicle::Cart => CART_FLOOR,
    }
}

pub(crate) fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    server: Res<AssetServer>,
    feed: Res<Feed>,
) {
    let block = meshes.add(Cuboid::default());
    let wheel = meshes.add(Cylinder::new(0.46, 0.33));
    let stud = meshes.add(Cylinder::new(0.32, 0.06));
    let paint = materials.add(color(0x326866));
    let cart_paint = materials.add(color(0xc9b458));
    let rubber = materials.add(color(0x272a2a));
    let steel = materials.add(color(0x6d7377));
    let crate_wood: Vec<_> = ROUTE_COLORS
        .iter()
        .map(|&c| materials.add(color(c)))
        .collect();
    commands.spawn((
        SaltHandLoad,
        Mesh3d(block.clone()),
        MeshMaterial3d(crate_wood[0].clone()),
        Transform::default().with_scale(CRATE),
        Visibility::Hidden,
    ));
    // The authored truck (scripts/blender-depot-truck.py) is in metres with its
    // origin on the road and the cab facing +Z; its open bed floor is at
    // 1.06 m, under the cargo crates below.
    let model = server.load("models/tango/harbor/depot_truck.glb#Scene0");
    let amber = Color::srgb(1., 0.52, 0.12);
    let stall_lamp = materials.add(StandardMaterial {
        base_color: amber,
        emissive: amber.to_linear() * 3.,
        ..default()
    });
    let crates = |parent: &mut ChildSpawnerCommands| {
        for slot in 0..FISH_SLOTS {
            for (route, wood) in crate_wood.iter().enumerate() {
                parent.spawn((
                    CrateLoad { slot, route },
                    Mesh3d(block.clone()),
                    MeshMaterial3d(wood.clone()),
                    Transform::default(),
                    Visibility::Hidden,
                ));
            }
        }
    };
    commands
        .spawn((
            Truck(Vehicle::Truck),
            Transform::default(),
            Visibility::Hidden,
        ))
        .with_children(|truck| {
            truck.spawn((SceneRoot(model), Transform::default()));
            // Steady amber marks the truck stopped in the road, including in daylight.
            truck.spawn((
                StallLamp,
                Mesh3d(block.clone()),
                MeshMaterial3d(stall_lamp),
                // Fit over the lantern on the authored cab roof.
                Transform::from_xyz(0., 2.035, 1.8).with_scale(Vec3::new(0.28, 0.13, 0.23)),
                Visibility::Hidden,
            ));
            crates(truck);
        });
    // The utility cart: a low flat bed on four small wheels, a bench seat and
    // a canopy frame at the front, facing +Z like the truck.
    commands
        .spawn((
            Truck(Vehicle::Cart),
            Transform::default(),
            Visibility::Hidden,
        ))
        .with_children(|cart| {
            let parts = [
                // Bed.
                (
                    Vec3::new(0., 0.5, -0.45),
                    Vec3::new(1.3, 0.24, 2.3),
                    &cart_paint,
                ),
                // Seat and its back.
                (
                    Vec3::new(0., 0.85, 0.95),
                    Vec3::new(1.1, 0.16, 0.55),
                    &rubber,
                ),
                (Vec3::new(0., 1.15, 0.7), Vec3::new(1.1, 0.5, 0.1), &rubber),
                // Canopy posts and roof.
                (
                    Vec3::new(-0.55, 1.45, 1.15),
                    Vec3::new(0.07, 1.6, 0.07),
                    &steel,
                ),
                (
                    Vec3::new(0.55, 1.45, 1.15),
                    Vec3::new(0.07, 1.6, 0.07),
                    &steel,
                ),
                (
                    Vec3::new(0., 2.25, 0.95),
                    Vec3::new(1.3, 0.08, 0.9),
                    &cart_paint,
                ),
            ];
            for (at, size, look) in parts {
                cart.spawn((
                    Mesh3d(block.clone()),
                    MeshMaterial3d(look.clone()),
                    Transform::from_translation(at).with_scale(size),
                ));
            }
            for (x, z) in [(-0.68, 0.9), (0.68, 0.9), (-0.68, -1.2), (0.68, -1.2)] {
                cart.spawn((
                    Mesh3d(wheel.clone()),
                    MeshMaterial3d(rubber.clone()),
                    Transform::from_xyz(x, 0.3, z)
                        .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2))
                        .with_scale(Vec3::new(0.65, 0.6, 0.65)),
                ));
            }
            crates(cart);
        });
    commands
        .spawn((Trolley, Transform::default(), Visibility::Hidden))
        .with_children(|cart| {
            cart.spawn((
                Mesh3d(block.clone()),
                MeshMaterial3d(paint.clone()),
                Transform::from_xyz(0., 0.22, 0.).with_scale(Vec3::new(0.94, 0.2, 1.15)),
            ));
            // The driver walks behind the load, with the grip at hand height.
            for (at, size) in [
                (Vec3::new(-0.38, 0.70, -0.53), Vec3::new(0.07, 0.88, 0.07)),
                (Vec3::new(0.38, 0.70, -0.53), Vec3::new(0.07, 0.88, 0.07)),
                (Vec3::new(0., 1.14, -0.66), Vec3::new(0.83, 0.08, 0.33)),
            ] {
                cart.spawn((
                    Mesh3d(block.clone()),
                    MeshMaterial3d(paint.clone()),
                    Transform::from_translation(at).with_scale(size),
                ));
            }
            for x in [-0.49, 0.49] {
                cart.spawn((
                    Mesh3d(wheel.clone()),
                    MeshMaterial3d(rubber.clone()),
                    Transform::from_xyz(x, 0.18, 0.)
                        .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2))
                        .with_scale(Vec3::splat(0.4)),
                ));
            }
            for slot in 0..FISH_SLOTS {
                for (route, wood) in crate_wood.iter().enumerate() {
                    cart.spawn((
                        CrateLoad { slot, route },
                        Mesh3d(block.clone()),
                        MeshMaterial3d(wood.clone()),
                        Transform::from_xyz(0., 0.49 + slot as f32 * 0.35, 0.)
                            .with_scale(Vec3::new(0.76, 0.35, 0.68)),
                        Visibility::Hidden,
                    ));
                }
            }
        });
    // Each shop's road: studs from the depot to the stop, and a flag at the
    // stop for a shop that is still waiting.
    for (route, road) in feed.view.freight_routes.iter().enumerate() {
        let c = Color::from(color(route_color(route)));
        let lit = materials.add(StandardMaterial {
            base_color: c,
            emissive: c.to_linear() * 2.5,
            ..default()
        });
        let dim = materials.add(StandardMaterial {
            base_color: c.with_alpha(0.55),
            alpha_mode: AlphaMode::Blend,
            ..default()
        });
        let park = park(&feed, road.depot, road.stop);
        for k in 0..STUDS {
            let t = (k as f64 + 0.5) / STUDS as f64 * park;
            let (at, _) = road_pose(&feed, road.depot, road.stop, t);
            commands.spawn((
                RouteStud {
                    route,
                    lit: lit.clone(),
                    dim: dim.clone(),
                },
                Mesh3d(stud.clone()),
                MeshMaterial3d(dim.clone()),
                Transform::from_translation(at - Vec3::Y * 0.33),
                Visibility::Hidden,
            ));
        }
        let (at, heading) = road_pose(&feed, road.depot, road.stop, park);
        let side = Vec3::new(-heading.sin() as f32, 0., heading.cos() as f32) * 2.6;
        commands
            .spawn((
                RouteFlag(route),
                Transform::from_translation(at + side - Vec3::Y * 0.37),
                Visibility::Hidden,
            ))
            .with_children(|flag| {
                flag.spawn((
                    Mesh3d(block.clone()),
                    MeshMaterial3d(steel.clone()),
                    Transform::from_xyz(0., 1.6, 0.).with_scale(Vec3::new(0.08, 3.2, 0.08)),
                ));
                flag.spawn((
                    Mesh3d(block.clone()),
                    MeshMaterial3d(lit.clone()),
                    Transform::from_xyz(0.45, 2.85, 0.).with_scale(Vec3::new(0.9, 0.55, 0.04)),
                ));
            });
    }
}

/// The road position a fraction `t` of the way from `from` to `to`.
fn road_pose(feed: &Feed, from: Id, to: Id, t: f64) -> (Vec3, f64) {
    let (point, heading) = feed.data.leg(from, to).sample(t);
    let mut position = world(point);
    position.y = crate::terrain::surface(&feed.ground, point[0], point[1]).max(0.) as f32 + 0.37;
    (position, heading)
}

/// How far along the depot-to-stop leg a vehicle parks: the stop itself on
/// an open square, or at the door of a shop it drives up to.
fn park(feed: &Feed, depot: Id, stop: Id) -> f64 {
    let d = &feed.data;
    if d.rooms[stop].outdoor {
        return 1.;
    }
    let Some(door) = d.door(stop) else {
        return 0.9;
    };
    let leg = d.leg(depot, stop);
    let off = |t: f64| {
        let (p, _) = leg.sample(t);
        (p[0] - door[0]).hypot(p[1] - door[1])
    };
    (0..=40)
        .map(|k| k as f64 / 40.)
        .min_by(|a, b| off(*a).total_cmp(&off(*b)))
        .unwrap_or(0.9)
}

fn route_of(frame: &Frame, shop: Id) -> usize {
    frame
        .freight_routes
        .iter()
        .position(|route| route.shop == shop)
        .unwrap_or(0)
}

fn moving(feed: &Feed, truck: &FreightTruck) -> Option<f64> {
    let i = truck.driver?;
    let a = &feed.view.poses[i];
    (matches!(
        truck.stage,
        Some(FreightStage::Outbound | FreightStage::Returning)
    ) && a.act == Act::Travel)
        .then(|| progress(&feed.view, a))
}

fn replacement(feed: &Feed) -> Option<RoadRecovery> {
    feed.view.freight.iter().find_map(|truck| {
        truck
            .recovery
            .filter(|r| r.replacement && r.responder.is_some())
    })
}

fn replacement_pose(feed: &Feed, r: RoadRecovery) -> (Vec3, f64) {
    let phase = if r.arrived {
        1.
    } else {
        progress(&feed.view, &feed.view.poses[r.responder.unwrap()])
    };
    let fraction = (r.fraction * phase).min(park(feed, r.depot, r.stop));
    let (mut at, heading) = road_pose(feed, r.depot, r.stop, fraction);
    at += Vec3::new(-heading.sin() as f32, 0., heading.cos() as f32) * DEPOT_BAY;
    (at, heading)
}

fn fish_slot(vehicle: Vehicle, slot: usize) -> Vec3 {
    let front = if vehicle == Vehicle::Truck {
        -0.25
    } else {
        0.15
    };
    Vec3::new(
        (slot % 2) as f32 * 0.55 - 0.275,
        floor(vehicle) + FISH_CRATE.y / 2.,
        front - (slot / 2) as f32 * 0.46,
    )
}

/// Lift each crate over the tailgate during the driver's loading action.
fn loading_crate(bed: Vec3, phase: f32, slot: usize, count: usize) -> Option<Vec3> {
    let lift = phase * (count + 1) as f32 - slot as f32;
    if lift <= 0. {
        return None;
    }
    if lift >= 2. {
        return Some(bed);
    }
    let start = Vec3::new(bed.x, bed.y - 0.4, -2.8);
    let lift = lift / 2.;
    let mut point = start.lerp(bed, lift);
    point.y += 1.25 * (std::f32::consts::PI * lift).sin();
    Some(point)
}

fn vehicle_rotation(heading: f64) -> Quat {
    Quat::from_rotation_y((std::f64::consts::FRAC_PI_2 - heading) as f32)
}

/// Where a vehicle stands and which way it faces.
pub(crate) fn vehicle_pose(feed: &Feed, truck: &FreightTruck) -> (Vec3, f64) {
    if truck.vehicle == Vehicle::Cart
        && let Some(r) = replacement(feed)
    {
        return replacement_pose(feed, r);
    }
    let park = park(feed, truck.depot, truck.pier);
    let along = |t: f64| road_pose(feed, truck.depot, truck.pier, t.min(park));
    match (truck.stage, moving(feed, truck)) {
        (Some(FreightStage::Stalled), _) => along(truck.recovery.unwrap().fraction),
        (Some(FreightStage::Outbound), Some(f)) => along(f),
        (Some(FreightStage::Returning), Some(f)) => {
            let (at, heading) = along(1. - f);
            (at, heading + std::f64::consts::PI)
        }
        (Some(FreightStage::AtPier), _) => along(park),
        _ => {
            // Parked at the depot, the cart in the bay beside the truck.
            let (mut at, heading) = along(0.);
            if truck.vehicle == Vehicle::Cart {
                at += Vec3::new(-heading.sin() as f32, 0., heading.cos() as f32) * DEPOT_BAY;
            }
            (at, heading)
        }
    }
}

pub(crate) fn roadside_pose(feed: &Feed, i: Id) -> Option<(Vec3, Option<f64>, bool)> {
    let r = feed.view.freight.iter().find_map(|truck| truck.recovery)?;
    let pose = &feed.view.poses[i];
    let shoulder = |fraction: f64, offset: f32| {
        let (mut at, heading) = road_pose(feed, r.depot, r.stop, fraction);
        at += Vec3::new(-heading.sin() as f32, 0., heading.cos() as f32) * offset;
        (at, heading)
    };
    if r.driver == i && !r.returning {
        let (at, heading) = shoulder(r.fraction, 1.65);
        return Some((at, Some(heading - std::f64::consts::FRAC_PI_2), false));
    }
    if r.responder != Some(i) {
        return None;
    }
    if r.replacement {
        let (at, heading) = replacement_pose(feed, r);
        let rotation = vehicle_rotation(heading);
        let offset = if r.arrived {
            Vec3::new(0.9, 0., -0.65)
        } else {
            Vec3::Z
        };
        let facing = if r.arrived {
            heading + std::f64::consts::FRAC_PI_2
        } else {
            heading
        };
        return Some((at + rotation * offset, Some(facing), false));
    }
    let origin = if pose.room == r.depot {
        0.
    } else {
        park(feed, r.depot, r.stop)
    };
    let walking = !r.arrived || r.returning;
    let phase = progress(&feed.view, pose);
    let toward = if r.returning {
        1. - phase
    } else if r.arrived {
        1.
    } else {
        phase
    };
    let (at, heading) = shoulder(origin + (r.fraction - origin) * toward, -1.65);
    let forward = (origin < r.fraction) != r.returning;
    Some((
        at,
        Some(if forward {
            heading
        } else {
            heading + std::f64::consts::PI
        }),
        walking,
    ))
}

pub(crate) fn riding(feed: &Feed, i: Id) -> bool {
    replacement(feed).is_some_and(|r| !r.arrived && r.responder == Some(i))
        || feed
            .view
            .freight
            .iter()
            .any(|truck| truck.driver == Some(i) && moving(feed, truck).is_some())
}

pub(crate) fn ride_pose(feed: &Feed, i: Id) -> Option<(Vec3, Option<f64>, bool)> {
    let truck = feed
        .view
        .freight
        .iter()
        .find(|truck| truck.driver == Some(i) && moving(feed, truck).is_some())?;
    let (at, heading) = vehicle_pose(feed, truck);
    Some((at, Some(heading), false))
}

type CrateQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static CrateLoad,
        &'static mut Transform,
        &'static mut Visibility,
    ),
    (Without<Truck>, Without<Trolley>),
>;

pub(crate) fn update(
    feed: Res<Feed>,
    mut trucks: Query<
        (&Truck, &Children, &mut Transform, &mut Visibility),
        (Without<Trolley>, Without<CrateLoad>),
    >,
    mut carts: Query<
        (&Children, &mut Transform, &mut Visibility),
        (With<Trolley>, Without<Truck>, Without<CrateLoad>),
    >,
    mut crates: CrateQuery,
    mut stall_lamp: Query<
        &mut Visibility,
        (
            With<StallLamp>,
            Without<Truck>,
            Without<Trolley>,
            Without<CrateLoad>,
            Without<RouteStud>,
            Without<RouteFlag>,
        ),
    >,
    mut studs: Query<
        (
            &RouteStud,
            &mut MeshMaterial3d<StandardMaterial>,
            &mut Visibility,
        ),
        (
            Without<Truck>,
            Without<Trolley>,
            Without<CrateLoad>,
            Without<RouteFlag>,
        ),
    >,
    mut flags: Query<
        (&RouteFlag, &mut Visibility),
        (
            Without<Truck>,
            Without<Trolley>,
            Without<CrateLoad>,
            Without<RouteStud>,
        ),
    >,
) {
    let frame = &feed.view;
    let stalled = frame
        .freight
        .iter()
        .any(|truck| truck.vehicle == Vehicle::Truck && truck.stage == Some(FreightStage::Stalled));
    for mut lamp in &mut stall_lamp {
        *lamp = if stalled {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    let recovery = replacement(&feed).filter(|r| r.arrived);
    for (kind, children, mut transform, mut visible) in &mut trucks {
        let Some(truck) = frame.freight.iter().find(|t| t.vehicle == kind.0) else {
            *visible = Visibility::Hidden;
            continue;
        };
        let (mut at, heading) = vehicle_pose(&feed, truck);
        at.y += 0.01;
        transform.translation = at;
        transform.rotation = Quat::from_rotation_y((std::f64::consts::FRAC_PI_2 - heading) as f32);
        *visible = Visibility::Inherited;
        // Bags on the bed: on loading and on the road out, this shop's; any
        // other shop's riding along behind them until they are delivered.
        let commission = frame
            .cart_freight
            .as_ref()
            .is_some_and(|c| truck.order == Some(c.order));
        let own = match truck.stage {
            _ if commission => 0,
            Some(FreightStage::Loading | FreightStage::Outbound | FreightStage::Stalled) => {
                truck.units
            }
            Some(FreightStage::AtPier) if truck.pier == truck.market => truck.units,
            _ => 0,
        };
        let loading = (kind.0 == Vehicle::Truck
            && truck.stage == Some(FreightStage::Loading)
            && truck.order.is_some())
        .then_some(truck.driver)
        .flatten()
        .map(|driver| progress(frame, &frame.poses[driver]) as f32);
        if truck.cargo == FISH_CARGO {
            let route = route_of(frame, truck.market);
            let transfer = recovery.filter(|_| kind.0 == Vehicle::Truck && own > 0);
            for child in children.iter() {
                let Ok((place, mut pose, mut visibility)) = crates.get_mut(child) else {
                    continue;
                };
                let mut point = fish_slot(kind.0, place.slot);
                if let Some(r) = transfer {
                    let (cart_at, cart_heading) = replacement_pose(&feed, r);
                    let destination = cart_at
                        + Vec3::Y * 0.01
                        + vehicle_rotation(cart_heading) * fish_slot(Vehicle::Cart, place.slot);
                    let destination = transform.rotation.inverse() * (destination - at);
                    // Stagger the lifts in pairs across the real loading pause.
                    let phase = progress(frame, &frame.poses[r.responder.unwrap()]) as f32;
                    let lift = (phase * (own.div_ceil(2) + 1) as f32 - (place.slot / 2) as f32)
                        .clamp(0., 1.);
                    point = point.lerp(destination, lift);
                    point.y += 0.75 * (std::f32::consts::PI * lift).sin();
                }
                let loading_point = loading.map_or(Some(point), |phase| {
                    loading_crate(point, phase, place.slot, own)
                });
                *pose = Transform::from_translation(loading_point.unwrap_or(point))
                    .with_scale(FISH_CRATE);
                *visibility = if place.route == route && place.slot < own && loading_point.is_some()
                {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
            continue;
        }
        let mut load = vec![(route_of(frame, truck.market), own.div_ceil(BAGS_PER_CRATE))];
        if let Some(next) = truck.then {
            load.push((
                route_of(frame, next.shop),
                next.units.div_ceil(BAGS_PER_CRATE),
            ));
        }
        let mut remaining = slots(kind.0).len();
        for (_, count) in &mut load {
            *count = (*count).min(remaining);
            remaining -= *count;
        }
        show_load(children, &mut crates, &load);
        let count = slots(kind.0).len() - remaining;
        for child in children.iter() {
            let Ok((place, mut pose, mut visibility)) = crates.get_mut(child) else {
                continue;
            };
            let Some(&(x, z)) = slots(kind.0).get(place.slot) else {
                continue;
            };
            let bed = Vec3::new(x, floor(kind.0) + CRATE.y / 2., z);
            let point = loading.map_or(Some(bed), |phase| {
                loading_crate(bed, phase, place.slot, count)
            });
            *pose = Transform::from_translation(point.unwrap_or(bed)).with_scale(CRATE);
            if point.is_none() {
                *visibility = Visibility::Hidden;
            }
        }
    }
    let trolley = frame.freight.iter().find(|truck| {
        truck.stage == Some(FreightStage::AtPier)
            && truck.units > 0
            && truck.pier != truck.market
            && feed.data.rooms[truck.market].key != "kitt-store"
            && !frame
                .cart_freight
                .as_ref()
                .is_some_and(|c| truck.order == Some(c.order))
    });
    for (children, mut transform, mut visible) in &mut carts {
        let Some((truck, i)) = trolley.and_then(|truck| Some((truck, truck.driver?))) else {
            *visible = Visibility::Hidden;
            continue;
        };
        let (at, heading, _) = sample_pose(&feed, i);
        let h = heading.unwrap_or_default();
        transform.translation = at + Vec3::new(h.cos() as f32, 0., h.sin() as f32) * 1.15;
        transform.rotation = Quat::from_rotation_y((std::f64::consts::FRAC_PI_2 - h) as f32);
        *visible = Visibility::Inherited;
        let route = route_of(frame, truck.market);
        let fish = truck.cargo == FISH_CARGO;
        for child in children.iter() {
            if let Ok((place, mut pose, _)) = crates.get_mut(child) {
                let slot = place.slot;
                *pose = if fish {
                    Transform::from_xyz(
                        (slot % 2) as f32 * 0.44 - 0.22,
                        0.51 + (slot / 4) as f32 * 0.38,
                        (slot / 2 % 2) as f32 * 0.42 - 0.21,
                    )
                    .with_scale(Vec3::new(0.42, 0.38, 0.40))
                } else {
                    Transform::from_xyz(0., 0.49 + slot as f32 * 0.35, 0.)
                        .with_scale(Vec3::new(0.76, 0.35, 0.68))
                };
            }
        }
        let count = if fish {
            truck.units
        } else {
            truck.units.div_ceil(BAGS_PER_CRATE).min(3)
        };
        show_load(children, &mut crates, &[(route, count)]);
    }
    for (stud, mut look, mut visible) in &mut studs {
        let Some(road) = frame.freight_routes.get(stud.route) else {
            *visible = Visibility::Hidden;
            continue;
        };
        // A road glows while a vehicle drives it for its shop.
        let driven = frame
            .freight
            .iter()
            .any(|truck| truck.pier == road.stop && moving(&feed, truck).is_some());
        *visible = if driven || road.order.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        let want = if driven { &stud.lit } else { &stud.dim };
        if look.0 != *want {
            look.0 = want.clone();
        }
    }
    for (flag, mut visible) in &mut flags {
        let waiting = frame
            .freight_routes
            .get(flag.0)
            .is_some_and(FreightRoute::waiting);
        *visible = if waiting {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

/// Show `crates` crates in each listed shop colour, filling slots in order.
fn show_load(children: &Children, crates: &mut CrateQuery, load: &[(usize, usize)]) {
    let mut shown = vec![];
    let mut next = 0;
    for &(route, n) in load {
        for _ in 0..n {
            shown.push((next, route));
            next += 1;
        }
    }
    for child in children.iter() {
        if let Ok((place, _, mut visible)) = crates.get_mut(child) {
            *visible = if shown.contains(&(place.slot, place.route)) {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
        }
    }
}

pub(crate) fn show_salt_hand_load(
    feed: Res<Feed>,
    mut load: Query<(&mut Transform, &mut Visibility), With<SaltHandLoad>>,
) {
    let frame = &feed.view;
    let courier = frame
        .freight
        .iter()
        .find_map(|truck| {
            let who = truck.driver?;
            (truck.stage == Some(FreightStage::AtPier)
                && truck.units > 0
                && frame.poses[who].order.is_some()
                && feed.data.rooms[truck.market].key == "kitt-store")
                .then_some(who)
        })
        .or_else(|| {
            frame.missed_freight.as_ref().and_then(|miss| {
                let pickup =
                    preview_story::incidents::salt_pickup(miss, |who| frame.poses.get(who)?.order)?;
                let by_vehicle = frame.freight.iter().any(|truck| {
                    truck.driver == Some(pickup.actor)
                        && (truck.order == Some(miss.order)
                            || truck.then.is_some_and(|drop| drop.order == miss.order))
                });
                (!by_vehicle && frame.poses[pickup.actor].act == Act::Travel)
                    .then_some(pickup.actor)
            })
        });
    for (mut transform, mut visibility) in &mut load {
        if let Some(who) = courier {
            let (at, heading, _) = sample_pose(&feed, who);
            let h = heading.unwrap_or_default() as f32;
            transform.translation = at + Vec3::new(h.cos() * 0.52, 1.05, h.sin() * 0.52);
            transform.rotation = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2 - h);
        }
        visibility.set_if_neq(if courier.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// Plain words for one shop's road: who serves it, or that it still waits.
pub(crate) fn route_status(d: &sim_core::Content, frame: &Frame, route: &FreightRoute) -> String {
    if let Some(cart) = frame
        .cart_freight
        .as_ref()
        .filter(|c| c.workshop == route.shop)
    {
        return cart.status.clone();
    }
    let depot = &d.rooms[route.depot].name;
    let Some(order) = route.order else {
        let connection = if d.rooms[route.shop].key == "kitt-store" {
            "by road and ferry"
        } else {
            "by road"
        };
        return format!("Salt {connection} from the {depot} · nothing on order");
    };
    if let Some(truck) = frame
        .freight
        .iter()
        .find(|t| t.order == Some(order) && t.stage == Some(FreightStage::Stalled))
    {
        return format!(
            "Salt order #{order} · waiting for {} bags on the stalled depot truck",
            truck.units
        );
    }
    if let Some(vehicle) = route.serving {
        let truck = frame.freight.iter().find(|t| t.vehicle == vehicle);
        let units = truck.map_or(0, |t| t.units);
        let who = truck
            .and_then(|t| t.driver)
            .map_or(String::new(), |i| format!(" by {}", d.people[i].name));
        return format!(
            "Salt order #{order} · the {} is serving it{who} with {units} bags",
            vehicle.name()
        );
    }
    if let Some(vehicle) = route.next {
        let truck = frame.freight.iter().find(|t| t.vehicle == vehicle);
        let units = truck.and_then(|t| t.then).map_or(0, |aboard| aboard.units);
        let first = truck.map_or("other shop", |t| d.rooms[t.market].name.as_str());
        return format!(
            "Salt order #{order} · still waiting: {units} bags aboard the {}, coming after the {first}",
            vehicle.name()
        );
    }
    format!("Salt order #{order} · still waiting for a vehicle or a hand at the {depot}")
}

pub(crate) fn caption(data: &sim_core::Content, frame: &Frame, i: Id) -> Option<(String, String)> {
    let pose = &frame.poses[i];
    if let Some(stack) = frame.store_stack.filter(|stack| {
        pose.room == stack.store
            && matches!(pose.act, Act::Work | Act::Assist)
            && (stack.keeper == i || stack.helper == Some(i))
    }) {
        return Some((
            if let Some(helper) = stack.helper {
                let partner = if i == stack.keeper {
                    helper
                } else {
                    stack.keeper
                };
                format!(
                    "Splitting the salt lifts with {} · consignment #{}",
                    data.people[partner].name, stack.order
                )
            } else {
                format!("Stacking salt alone · consignment #{}", stack.order)
            },
            data.rooms[stack.store].name.clone(),
        ));
    }
    if let Some(r) = frame
        .freight
        .iter()
        .filter_map(|t| t.recovery)
        .find(|r| r.responder == Some(i))
    {
        let action = if r.returning {
            "walking back from the depot truck"
        } else if r.arrived {
            "helping repair the depot truck"
        } else {
            "walking to the stalled depot truck"
        };
        return Some((
            action.into(),
            format!("road to {}", data.rooms[r.stop].name),
        ));
    }
    let truck = frame.freight.iter().find(|t| t.driver == Some(i))?;
    let shop = &data.rooms[truck.market].name;
    let vehicle = truck.vehicle.name();
    if let Some(cart) = frame
        .cart_freight
        .as_ref()
        .filter(|c| truck.order == Some(c.order))
    {
        let task = match truck.stage? {
            FreightStage::Loading => "loading the wheelset onto the utility cart",
            FreightStage::Stalled => return None,
            FreightStage::Outbound => "driving the wheelset to Market walk",
            FreightStage::AtPier if truck.units > 0 => "taking the wheelset into the Workshop",
            FreightStage::AtPier => "walking back to the utility cart",
            FreightStage::Returning => "returning the empty utility cart to the Harbor",
        };
        return Some((
            format!("{task} · order #{}", cart.order),
            data.rooms[pose.target].name.clone(),
        ));
    }
    if data.rooms[truck.market].key == "kitt-store"
        && truck.stage == Some(FreightStage::AtPier)
        && truck.units > 0
    {
        let order = truck.order?;
        let task =
            if data.ferry_between(pose.room, pose.target).is_some() && pose.act == Act::Travel {
                "crossing on the ferry"
            } else if data.rooms[pose.room].key == "bay-isle-pier" && pose.act == Act::Wait {
                "waiting at the pier for the ferry"
            } else if data.rooms[pose.room].town == data.rooms[truck.market].town {
                "carrying salt from the landing to the store"
            } else {
                "carrying salt to the Island store by ferry"
            };
        return Some((
            format!("{task} · consignment #{order}"),
            data.rooms[pose.target].name.clone(),
        ));
    }
    let next = truck
        .then
        .map(|aboard| (aboard.units, data.rooms[aboard.shop].name.as_str()));
    let task = match truck.stage? {
        FreightStage::Loading => match next {
            Some((n, other)) => format!(
                "loading the {vehicle}: {} bags for the {shop}, {n} for the {other}",
                truck.units
            ),
            None => format!(
                "loading {} {} onto the {vehicle} for the {shop}",
                truck.units, truck.cargo
            ),
        },
        FreightStage::Stalled if truck.units == 0 => {
            format!("reseating the belt on the empty {vehicle}")
        }
        FreightStage::Stalled => format!(
            "waiting beside the stalled {vehicle} with {} {} for the {shop}",
            truck.units, truck.cargo
        ),
        FreightStage::Outbound => match next {
            Some((n, other)) => format!(
                "driving the {vehicle} with {} bags to the {shop}, then {n} to the {other}",
                truck.units
            ),
            None => format!(
                "driving the {vehicle} with {} {} to the {shop}",
                truck.units, truck.cargo
            ),
        },
        FreightStage::AtPier if truck.units > 0 && truck.pier == truck.market => {
            format!("unloading {} bags at the {shop} door", truck.units)
        }
        FreightStage::AtPier if truck.units > 0 => {
            format!(
                "taking {} {} by trolley to the {shop}",
                truck.units, truck.cargo
            )
        }
        FreightStage::AtPier if pose.act == Act::Wait && pose.room == truck.pier => {
            format!("waiting to drive the {vehicle} back to the depot")
        }
        FreightStage::AtPier => format!("walking back to the {vehicle} after delivery"),
        FreightStage::Returning => match next {
            Some((n, other)) => {
                format!("driving back by the depot with {n} bags still aboard for the {other}")
            }
            None => format!("driving the empty {vehicle} back after delivering to the {shop}"),
        },
    };
    let place = if truck.stage == Some(FreightStage::Stalled) {
        format!("road to {}", data.rooms[truck.pier].name)
    } else {
        data.rooms[pose.target].name.clone()
    };
    Some((task, place))
}

pub(crate) fn capture_stage(truck: FreightTruck, scene: &str) -> bool {
    match (scene, truck.stage) {
        ("loaded", Some(FreightStage::Outbound))
        | ("loading", Some(FreightStage::Loading))
        | ("return", Some(FreightStage::Returning)) => true,
        ("stalled", Some(FreightStage::Stalled)) => truck.recovery.is_some_and(|r| !r.arrived),
        ("roadside-help", Some(FreightStage::Stalled)) => truck.recovery.is_some_and(|r| r.arrived),
        ("delivered", Some(FreightStage::AtPier)) => truck.units == 0,
        _ => false,
    }
}

/// The vehicle to follow for a two-road view. `both-routes`: a vehicle is on
/// the road while both shops have orders, so one road is served and the other
/// is served too or still waiting. `detour`: a vehicle driving back by the
/// depot with the other shop's bags still aboard. `shed-road`: the truck
/// taking its second load to the shed after the market has been served.
pub(crate) fn capture_fleet(
    fleet: &[FreightTruck],
    routes: &[FreightRoute],
    scene: &str,
) -> Option<FreightTruck> {
    let on_road = |truck: &&FreightTruck| truck.stage == Some(FreightStage::Outbound);
    match scene {
        "both-routes" => (routes.len() >= 2 && routes.iter().all(|r| r.order.is_some()))
            .then(|| fleet.iter().find(on_road))
            .flatten()
            .copied(),
        "detour" => fleet
            .iter()
            .find(|t| t.stage == Some(FreightStage::Returning) && t.then.is_some())
            .copied(),
        "shed-road" => fleet
            .iter()
            .filter(on_road)
            .find(|t| {
                t.vehicle == Vehicle::Truck
                    && t.pier == t.market
                    && routes
                        .iter()
                        .any(|route| route.shop != t.market && route.order.is_none())
            })
            .copied(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truck_loading_staggers_crates_and_finishes_on_the_bed() {
        let bed = Vec3::new(-0.47, BED_FLOOR + CRATE.y / 2., -1.42);
        for count in [1, 4, FISH_SLOTS] {
            for slot in 0..count {
                assert_eq!(loading_crate(bed, 0., slot, count), None);
                assert_eq!(loading_crate(bed, 1., slot, count), Some(bed));
            }
        }
        let first = loading_crate(bed, 0.2, 0, 4).unwrap();
        assert!(first.y > bed.y && first.z < bed.z);
        assert_eq!(loading_crate(bed, 0.2, 1, 4), None);
    }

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
        // A full truck (16 bags) and a full cart (8 bags) fit their beds.
        assert!(CRATE_SLOTS.len() * BAGS_PER_CRATE >= 16);
        assert!(CART_SLOTS.len() * BAGS_PER_CRATE >= 8);
    }

    #[test]
    fn eight_fish_crates_fit_both_vehicles() {
        for (vehicle, half_width, back, front) in [
            (Vehicle::Truck, 0.95, -2.10, -0.03),
            (Vehicle::Cart, 0.65, -1.60, 0.67),
        ] {
            for slot in 0..FISH_SLOTS {
                let point = fish_slot(vehicle, slot);
                assert!(point.x.abs() + FISH_CRATE.x / 2. <= half_width);
                assert!(point.z - FISH_CRATE.z / 2. >= back);
                assert!(point.z + FISH_CRATE.z / 2. <= front);
                for other in 0..slot {
                    let separation = (point - fish_slot(vehicle, other)).abs();
                    assert!(separation.x >= FISH_CRATE.x || separation.z >= FISH_CRATE.z);
                }
            }
        }
    }

    /// The cart's crates rest on its bed, behind the seat and inside its sides.
    #[test]
    fn crates_sit_on_the_cart_bed() {
        for (x, z) in CART_SLOTS {
            assert!(x.abs() + CRATE.x / 2. <= 0.65);
            // The bed runs from z -1.6 to 0.7; the seat starts at z 0.67.
            assert!(z - CRATE.z / 2. >= -1.6 && z + CRATE.z / 2. <= 0.67);
        }
        let (a, b) = (CART_SLOTS[0], CART_SLOTS[1]);
        assert!((a.1 - b.1).abs() >= CRATE.z);
    }
}
