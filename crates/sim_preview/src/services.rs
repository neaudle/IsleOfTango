//! Lantern Bay's three service vehicles, drawn so each reads by its shape and
//! what it carries: the long blue ridge shuttle with a head in each occupied
//! window, the orange works van with the spare pole and toolbox on its bed
//! and an amber beacon, and the white care van with a green cross and its
//! patient and companion behind the driver. A striped barrier stands across
//! the ridge road while the line is down.
use super::{
    bridge::{Feed, Frame},
    progress,
    scene::{center, color, world},
};
use bevy::prelude::*;
use sim_core::{Gear, Id, ServiceRole, ServiceVehicle};

#[derive(Component)]
pub(crate) struct Body(ServiceRole);
/// A head in a seat, shown while that seat is taken.
#[derive(Component)]
pub(crate) struct Seat(usize);
#[derive(Component)]
pub(crate) struct Load(Gear);
#[derive(Component)]
pub(crate) struct Barrier;

/// How far apart parked vehicles stand on a shared square, in metres.
const BAY: f32 = 4.2;

/// Head positions (x, y, z) in each vehicle, driver's seat first.
fn seats(role: ServiceRole) -> &'static [(f32, f32, f32)] {
    match role {
        ServiceRole::Shuttle => &[
            (-0.5, 1.75, 1.7),
            (0.5, 1.75, 0.7),
            (-0.5, 1.75, 0.7),
            (0.5, 1.75, -0.4),
            (-0.5, 1.75, -0.4),
            (0.5, 1.75, -1.5),
            (-0.5, 1.75, -1.5),
        ],
        ServiceRole::Works => &[(-0.45, 1.65, 1.35), (0.45, 1.65, 1.35)],
        ServiceRole::Care => &[(-0.45, 1.75, 1.3), (0.45, 1.75, 0.2), (-0.45, 1.75, 0.2)],
    }
}

pub(crate) fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let block = meshes.add(Cuboid::default());
    let wheel = meshes.add(Cylinder::new(0.42, 0.3));
    let head = meshes.add(Sphere::new(0.2));
    let pole = meshes.add(Cylinder::new(0.12, 1.));
    let rubber = materials.add(color(0x24282a));
    let glass = materials.add(color(0x2c3b45));
    let skin = materials.add(color(0xd9a77c));
    let mut paint = |hex| materials.add(color(hex));
    let blue = paint(0x2f6fb3);
    let orange = paint(0xe0782a);
    let white = paint(0xeeeeea);
    let green = paint(0x2f9e5a);
    let amber = paint(0xffb52e);
    let red = paint(0xc0392b);
    let timber = paint(0x8a6a45);
    let stripe = paint(0xf4f1e8);
    // (role, [(centre, size, material)])
    let shapes: [(ServiceRole, Vec<(Vec3, Vec3, Handle<StandardMaterial>)>); 3] = [
        (
            ServiceRole::Shuttle,
            vec![
                // A long low bus: body, window band, roof sign.
                (
                    Vec3::new(0., 1.05, 0.),
                    Vec3::new(1.9, 1.1, 5.2),
                    blue.clone(),
                ),
                (
                    Vec3::new(0., 1.85, 0.),
                    Vec3::new(1.92, 0.5, 5.0),
                    glass.clone(),
                ),
                (
                    Vec3::new(0., 2.2, 0.),
                    Vec3::new(1.9, 0.12, 5.2),
                    blue.clone(),
                ),
                (
                    Vec3::new(0., 2.45, 1.8),
                    Vec3::new(1.2, 0.35, 0.1),
                    amber.clone(),
                ),
            ],
        ),
        (
            ServiceRole::Works,
            vec![
                // A cab up front and an open flatbed behind it.
                (
                    Vec3::new(0., 1.2, 1.3),
                    Vec3::new(1.8, 1.4, 1.5),
                    orange.clone(),
                ),
                (
                    Vec3::new(0., 1.6, 1.55),
                    Vec3::new(1.82, 0.5, 0.9),
                    glass.clone(),
                ),
                (
                    Vec3::new(0., 0.7, -0.9),
                    Vec3::new(1.8, 0.3, 2.9),
                    orange.clone(),
                ),
                (
                    Vec3::new(-0.88, 0.95, -0.9),
                    Vec3::new(0.06, 0.3, 2.9),
                    rubber.clone(),
                ),
                (
                    Vec3::new(0.88, 0.95, -0.9),
                    Vec3::new(0.06, 0.3, 2.9),
                    rubber.clone(),
                ),
                // The beacon on the cab roof.
                (
                    Vec3::new(0., 2.0, 1.3),
                    Vec3::new(0.3, 0.2, 0.3),
                    amber.clone(),
                ),
            ],
        ),
        (
            ServiceRole::Care,
            vec![
                // A tall white box van with a green band and a cross on each side.
                (
                    Vec3::new(0., 1.35, 0.),
                    Vec3::new(1.9, 1.9, 4.0),
                    white.clone(),
                ),
                (
                    Vec3::new(0., 1.85, 1.2),
                    Vec3::new(1.92, 0.5, 1.4),
                    glass.clone(),
                ),
                (
                    Vec3::new(0., 0.85, 0.),
                    Vec3::new(1.93, 0.22, 4.02),
                    green.clone(),
                ),
                (
                    Vec3::new(0.97, 1.6, -0.9),
                    Vec3::new(0.02, 0.7, 0.22),
                    green.clone(),
                ),
                (
                    Vec3::new(0.97, 1.6, -0.9),
                    Vec3::new(0.02, 0.22, 0.7),
                    green.clone(),
                ),
                (
                    Vec3::new(-0.97, 1.6, -0.9),
                    Vec3::new(0.02, 0.7, 0.22),
                    green.clone(),
                ),
                (
                    Vec3::new(-0.97, 1.6, -0.9),
                    Vec3::new(0.02, 0.22, 0.7),
                    green.clone(),
                ),
            ],
        ),
    ];
    for (role, parts) in shapes {
        let length = match role {
            ServiceRole::Shuttle => 2.,
            ServiceRole::Works => 1.6,
            ServiceRole::Care => 1.5,
        };
        commands
            .spawn((Body(role), Transform::default(), Visibility::Hidden))
            .with_children(|v| {
                for (at, size, look) in parts {
                    v.spawn((
                        Mesh3d(block.clone()),
                        MeshMaterial3d(look),
                        Transform::from_translation(at).with_scale(size),
                    ));
                }
                for x in [-0.9, 0.9] {
                    for z in [length, -length] {
                        v.spawn((
                            Mesh3d(wheel.clone()),
                            MeshMaterial3d(rubber.clone()),
                            Transform::from_xyz(x, 0.42, z)
                                .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
                        ));
                    }
                }
                for (n, &(x, y, z)) in seats(role).iter().enumerate() {
                    v.spawn((
                        Seat(n),
                        Mesh3d(head.clone()),
                        MeshMaterial3d(skin.clone()),
                        Transform::from_xyz(x, y, z),
                        Visibility::Hidden,
                    ));
                }
                if role == ServiceRole::Works {
                    // The spare pole lies along the bed, the toolbox beside it.
                    v.spawn((
                        Load(Gear::SparePole),
                        Mesh3d(pole.clone()),
                        MeshMaterial3d(timber.clone()),
                        Transform::from_xyz(-0.35, 1.0, -0.6)
                            .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))
                            .with_scale(Vec3::new(1., 4.4, 1.)),
                        Visibility::Hidden,
                    ));
                    v.spawn((
                        Load(Gear::Toolbox),
                        Mesh3d(block.clone()),
                        MeshMaterial3d(red.clone()),
                        Transform::from_xyz(0.45, 1.07, -1.6).with_scale(Vec3::new(0.6, 0.45, 0.5)),
                        Visibility::Hidden,
                    ));
                }
            });
    }
    // The barrier across the ridge road: striped rail on two posts and the
    // downed pole lying beside it.
    commands
        .spawn((Barrier, Transform::default(), Visibility::Hidden))
        .with_children(|b| {
            for x in [-1.6, 1.6] {
                b.spawn((
                    Mesh3d(block.clone()),
                    MeshMaterial3d(rubber.clone()),
                    Transform::from_xyz(x, 0.55, 0.).with_scale(Vec3::new(0.12, 1.1, 0.12)),
                ));
            }
            for k in 0..6 {
                let look = if k % 2 == 0 {
                    red.clone()
                } else {
                    stripe.clone()
                };
                b.spawn((
                    Mesh3d(block.clone()),
                    MeshMaterial3d(look),
                    Transform::from_xyz(-1.5 + k as f32 * 0.6, 1.0, 0.)
                        .with_scale(Vec3::new(0.6, 0.22, 0.1)),
                ));
            }
            b.spawn((
                Mesh3d(pole.clone()),
                MeshMaterial3d(timber.clone()),
                Transform::from_xyz(0.4, 0.25, 1.6)
                    .with_rotation(
                        Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)
                            * Quat::from_rotation_x(0.3),
                    )
                    .with_scale(Vec3::new(1., 5.5, 1.)),
            ));
        });
}

fn ground(feed: &Feed, at: Vec3) -> Vec3 {
    let y = crate::terrain::surface(&feed.ground, at.x as f64, at.z as f64).max(0.) as f32;
    Vec3::new(at.x, y, at.z)
}

fn leg_pose(feed: &Feed, from: Id, to: Id, t: f64) -> (Vec3, f64) {
    let (point, heading) = feed.data.leg(from, to).sample(t);
    (ground(feed, world(point)), heading)
}

/// How far into a room a vehicle drives: the square itself, or just short
/// of a building's door.
fn reach(feed: &Feed, to: Id) -> f64 {
    if feed.data.rooms[to].outdoor {
        1.
    } else {
        0.85
    }
}

fn moving(feed: &Feed, v: &ServiceVehicle) -> Option<f64> {
    let to = v.moving_to?;
    let a = &feed.view.poses[v.driver?];
    (a.act == sim_core::Act::Travel && a.target == to).then(|| progress(&feed.view, a))
}

/// Where a vehicle stands and which way it faces.
fn pose(feed: &Feed, v: &ServiceVehicle) -> (Vec3, f64) {
    if let (Some(to), Some(f)) = (v.moving_to, moving(feed, v)) {
        return leg_pose(feed, v.at, to, f.min(reach(feed, to)));
    }
    if v.from != v.at {
        let (at, heading) = leg_pose(feed, v.from, v.at, reach(feed, v.at));
        return (at + side(heading) * offset(v.role), heading);
    }
    // Parked at its base, each in its own bay.
    let (mut at, heading) = (ground(feed, center(&feed.data.rooms[v.at])), 0.);
    at += side(heading) * offset(v.role) + Vec3::new(6., 0., 6.);
    (at, heading)
}

fn side(heading: f64) -> Vec3 {
    Vec3::new(-heading.sin() as f32, 0., heading.cos() as f32)
}

fn offset(role: ServiceRole) -> f32 {
    match role {
        ServiceRole::Shuttle => 0.,
        ServiceRole::Works => BAY,
        ServiceRole::Care => -BAY,
    }
}

/// Whether this resident is riding a service vehicle now, hidden in its seat.
pub(crate) fn riding(feed: &Feed, i: Id) -> bool {
    feed.view
        .services
        .iter()
        .any(|v| moving(feed, v).is_some() && v.on_board().any(|j| j == i))
}

pub(crate) fn ride_pose(feed: &Feed, i: Id) -> Option<(Vec3, Option<f64>, bool)> {
    let v = feed
        .view
        .services
        .iter()
        .find(|v| moving(feed, v).is_some() && v.on_board().any(|j| j == i))?;
    let (at, heading) = pose(feed, v);
    Some((at, Some(heading), false))
}

type SeatQuery<'w, 's> = Query<
    'w,
    's,
    (&'static Seat, &'static mut Visibility),
    (Without<Body>, Without<Load>, Without<Barrier>),
>;
type LoadQuery<'w, 's> = Query<
    'w,
    's,
    (&'static Load, &'static mut Visibility),
    (Without<Body>, Without<Seat>, Without<Barrier>),
>;

pub(crate) fn update(
    feed: Res<Feed>,
    mut bodies: Query<
        (&Body, &Children, &mut Transform, &mut Visibility),
        (Without<Seat>, Without<Load>, Without<Barrier>),
    >,
    mut seats: SeatQuery,
    mut loads: LoadQuery,
    mut barrier: Query<
        (&mut Transform, &mut Visibility),
        (With<Barrier>, Without<Body>, Without<Seat>, Without<Load>),
    >,
) {
    let frame = &feed.view;
    for (body, children, mut transform, mut visible) in &mut bodies {
        let Some(v) = frame.services.iter().find(|v| v.role == body.0) else {
            *visible = Visibility::Hidden;
            continue;
        };
        let (at, heading) = pose(&feed, v);
        transform.translation = at + Vec3::Y * 0.01;
        transform.rotation = Quat::from_rotation_y((std::f64::consts::FRAC_PI_2 - heading) as f32);
        *visible = Visibility::Inherited;
        // Heads show for everyone aboard while it drives, and for the crew or
        // riders sitting in it while it waits.
        let shown = if moving(&feed, v).is_some() {
            v.on_board().count()
        } else {
            0
        };
        for child in children.iter() {
            if let Ok((seat, mut seen)) = seats.get_mut(child) {
                *seen = if seat.0 < shown {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
            if let Ok((load, mut seen)) = loads.get_mut(child) {
                *seen = if v.gear.contains(&load.0) {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
        }
    }
    for (mut transform, mut visible) in &mut barrier {
        let Some(c) = &frame.transport_closure else {
            *visible = Visibility::Hidden;
            continue;
        };
        let (at, heading) = leg_pose(&feed, c.from, c.to, 0.35);
        transform.translation = at;
        transform.rotation = Quat::from_rotation_y((std::f64::consts::FRAC_PI_2 - heading) as f32)
            * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        *visible = Visibility::Inherited;
    }
}

/// What a driver, crew member or rider is doing on a service vehicle, and
/// where it is going: the caption over their head.
pub(crate) fn caption(d: &sim_core::Content, f: &Frame, i: Id) -> Option<(String, String)> {
    let v = f.services.iter().find(|v| {
        v.driver == Some(i) || v.crew.contains(&i) || v.riders.iter().any(|r| r.0 == i)
    })?;
    let name = v.role.name();
    let goal = v.goal.map_or("", |g| d.rooms[g].name.as_str());
    let aboard = v.on_board().count().saturating_sub(1 + v.crew.len());
    let task = if v.driver == Some(i) {
        let load = match v.role {
            ServiceRole::Shuttle => format!("{aboard} of 6 seats taken"),
            ServiceRole::Works => {
                let gear: Vec<_> = v.gear.iter().map(|g| g.name()).collect();
                if gear.is_empty() {
                    "gear unloaded".to_string()
                } else {
                    gear.join(" and ")
                }
            }
            ServiceRole::Care => {
                let who: Vec<_> = v
                    .riders
                    .iter()
                    .filter(|r| r.2)
                    .map(|r| d.people[r.0].name.as_str())
                    .collect();
                if who.is_empty() {
                    "on the way to collect".to_string()
                } else {
                    who.join(" and ")
                }
            }
        };
        format!("driving the {name} · {load}")
    } else if v.crew.contains(&i) {
        format!("crew on the {name}")
    } else if let Some(&(_, alight, aboard)) = v.riders.iter().find(|r| r.0 == i) {
        let stop = &d.rooms[alight].name;
        if aboard {
            format!("riding the {name} to the {stop}")
        } else if v.role == ServiceRole::Care {
            format!("going out to the {name} at the curb")
        } else {
            format!("waiting for the {name} to the {stop}")
        }
    } else {
        return None;
    };
    Some((format!("{task}\n{}", v.status), format!("for the {goal}")))
}

/// Plain lines for the room panel: each vehicle at or bound for this room,
/// and trips to here that were missed or cut short.
pub(crate) fn room_lines(d: &sim_core::Content, f: &Frame, j: Id) -> Vec<String> {
    let mut lines = vec![];
    for v in &f.services {
        if v.at != j && v.goal != Some(j) && v.moving_to != Some(j) {
            continue;
        }
        let mut line = format!("{} · {} · {}", v.role.name(), v.role.dispatch(), v.status);
        let riders: Vec<_> = v
            .riders
            .iter()
            .map(|r| d.people[r.0].name.as_str())
            .collect();
        if !riders.is_empty() {
            line += &format!(" · riders: {}", riders.join(", "));
        }
        if !v.gear.is_empty() {
            let gear: Vec<_> = v.gear.iter().map(|g| g.name()).collect();
            line += &format!(" · carrying {}", gear.join(" and "));
        }
        lines.push(line);
    }
    if let Some(c) = f
        .transport_closure
        .as_ref()
        .filter(|c| c.from == j || c.to == j)
    {
        lines.push(format!(
            "Road to the {} closed to vehicles: {}",
            d.rooms[if c.from == j { c.to } else { c.from }].name,
            c.reason
        ));
    }
    lines
}

/// Missed, cut-short and delayed trips: who, which vehicle, where to, and
/// what it cost them.
pub(crate) fn notes_for<'a>(
    f: &'a Frame,
    who: Option<Id>,
) -> impl Iterator<Item = &'a sim_core::TransportNote> {
    f.transport_notes
        .iter()
        .rev()
        .filter(move |n| who.is_none_or(|w| n.who == w))
}

/// The vehicle to follow for a capture: its driver.
pub(crate) fn capture_driver(f: &Frame, stage: &str) -> Option<Id> {
    let role = match stage {
        "care-busy" => ServiceRole::Care,
        "works" => ServiceRole::Works,
        _ => ServiceRole::Shuttle,
    };
    f.services.iter().find(|v| v.role == role)?.driver
}
