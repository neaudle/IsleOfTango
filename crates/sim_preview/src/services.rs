//! Lantern Bay's three service vehicles, authored models that each read by
//! shape and what they carry: the long blue ridge shuttle with a head behind
//! each occupied window, the orange works van with the spare pole and toolbox
//! on its flatbed and an amber beacon, and the white care van with a green
//! band and cross and its patient and companion behind the driver. A striped barrier stands across
//! the ridge road while the line is down.
use super::{
    bridge::{Feed, Frame},
    progress,
    scene::{center, color, world},
};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, ScreenshotCaptured},
    scene::SceneInstance,
};
use sim_core::{Gear, Id, ServiceRole, ServiceVehicle};

#[derive(Component)]
pub(crate) struct Body(ServiceRole);
/// A head in a seat, shown while that seat is taken.
#[derive(Component)]
pub(crate) struct Seat(usize);
#[derive(Component)]
pub(crate) enum Load {
    Gear(Gear),
    BoardingLamp,
}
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

/// The authored model for each vehicle (scripts/blender-service-vehicles.py):
/// metres, origin on the road under the middle of the vehicle, facing +Z, in
/// the depot truck's style. Each leaves its seats and the works van's bed
/// clear for the heads and load spawned below; tinted glass lets the heads
/// read from outside.
fn model(role: ServiceRole) -> &'static str {
    match role {
        ServiceRole::Shuttle => "models/tango/transport/bay_shuttle.glb#Scene0",
        ServiceRole::Works => "models/tango/transport/works_van.glb#Scene0",
        ServiceRole::Care => "models/tango/transport/care_van.glb#Scene0",
    }
}

/// The spare pole on the works van: along the bed at x = -0.35 on the 0.85 m
/// steel deck, from behind the headache rack to a short overhang at the tail.
const POLE_AT: Vec3 = Vec3::new(-0.35, 0.97, -1.1);
const POLE_LENGTH: f32 = 3.1;
/// The toolbox on the deck beside the pole.
const TOOLBOX_AT: Vec3 = Vec3::new(0.45, 1.075, -1.6);
const TOOLBOX: Vec3 = Vec3::new(0.6, 0.45, 0.5);

pub(crate) fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    server: Res<AssetServer>,
) {
    let block = meshes.add(Cuboid::default());
    let head = meshes.add(Sphere::new(0.2));
    let pole = meshes.add(Cylinder::new(0.12, 1.));
    let rubber = materials.add(color(0x24282a));
    let skin = materials.add(color(0xd9a77c));
    let red = materials.add(color(0xc0392b));
    let boarding_lamp = materials.add(StandardMaterial {
        base_color: crate::style::raw(0xffcf79),
        unlit: true,
        ..default()
    });
    let timber = materials.add(color(0x8a6a45));
    let stripe = materials.add(color(0xf4f1e8));
    for role in [ServiceRole::Shuttle, ServiceRole::Works, ServiceRole::Care] {
        commands
            .spawn((Body(role), Transform::default(), Visibility::Hidden))
            .with_children(|v| {
                v.spawn((SceneRoot(server.load(model(role))), Transform::default()));
                for (n, &(x, y, z)) in seats(role).iter().enumerate() {
                    v.spawn((
                        Seat(n),
                        Mesh3d(head.clone()),
                        MeshMaterial3d(skin.clone()),
                        Transform::from_xyz(x, y, z),
                        Visibility::Hidden,
                    ));
                }
                if role == ServiceRole::Shuttle {
                    // A steady amber stripe on each side of the front roof lip,
                    // visible from the curb and from the ordinary overhead view.
                    for side in [-1., 1.] {
                        v.spawn((
                            Load::BoardingLamp,
                            Mesh3d(block.clone()),
                            MeshMaterial3d(boarding_lamp.clone()),
                            Transform::from_xyz(side, 2.20, 1.72)
                                .with_scale(Vec3::new(0.09, 0.16, 0.78)),
                            Visibility::Hidden,
                        ));
                    }
                }
                if role == ServiceRole::Works {
                    v.spawn((
                        Load::Gear(Gear::SparePole),
                        Mesh3d(pole.clone()),
                        MeshMaterial3d(timber.clone()),
                        Transform::from_translation(POLE_AT)
                            .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))
                            .with_scale(Vec3::new(1., POLE_LENGTH, 1.)),
                        Visibility::Hidden,
                    ));
                    v.spawn((
                        Load::Gear(Gear::Toolbox),
                        Mesh3d(block.clone()),
                        MeshMaterial3d(red.clone()),
                        Transform::from_translation(TOOLBOX_AT).with_scale(TOOLBOX),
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

/// Reserve a short part of the real leg for the curb handoff.
fn curb_fraction(feed: &Feed, v: &ServiceVehicle, to: Id) -> (f64, f64) {
    let driver = &feed.view.poses[v.driver.expect("moving service has a driver")];
    let window = (2. / (driver.end - driver.start).max(1) as f64).min(0.25);
    // Through riders stay in their seats when the shuttle starts its next leg.
    let board =
        if (v.role != ServiceRole::Shuttle || v.from == v.at) && v.riders.iter().any(|r| r.2) {
            window
        } else {
            0.
        };
    let exit = if v.riders.iter().any(|r| r.2 && gets_off(v, r.1, to)) {
        window
    } else {
        0.
    };
    (board, exit)
}

fn gets_off(v: &ServiceVehicle, alight: Id, to: Id) -> bool {
    alight == to || (v.role == ServiceRole::Care && v.goal == Some(to))
}

pub(crate) const SHUTTLE_STAND_OFFSET: Vec3 = Vec3::new(12., 0., 6.);

fn parked(feed: &Feed, role: ServiceRole, from: Id, at: Id) -> (Vec3, f64) {
    let room = &feed.data.rooms[at];
    if role == ServiceRole::Shuttle && room.key == "bay-pier-walk" {
        return (ground(feed, center(room) + SHUTTLE_STAND_OFFSET), 0.);
    }
    if from != at {
        let (point, heading) = leg_pose(feed, from, at, reach(feed, at));
        return (ground(feed, point + side(heading) * offset(role)), heading);
    }
    let point = center(&feed.data.rooms[at]) + side(0.) * offset(role) + Vec3::new(6., 0., 6.);
    (ground(feed, point), 0.)
}

/// Where a vehicle stands and which way it faces.
fn pose(feed: &Feed, v: &ServiceVehicle) -> (Vec3, f64) {
    let start = parked(feed, v.role, v.from, v.at);
    if let (Some(to), Some(f)) = (v.moving_to, moving(feed, v)) {
        if v.role == ServiceRole::Works {
            return leg_pose(feed, v.at, to, f.min(reach(feed, to)));
        }
        let (board, exit) = curb_fraction(feed, v, to);
        let t = ((f - board) / (1. - board - exit)).clamp(0., 1.);
        let end = parked(feed, v.role, v.at, to);
        if board > 0. && t == 0. {
            return start;
        }
        if exit > 0. && t == 1. {
            return end;
        }
        let (at, heading) = leg_pose(feed, v.at, to, t * reach(feed, to));
        // Blend the parked bay into the road over the ends of the drive.
        let (road_start, _) = leg_pose(feed, v.at, to, 0.);
        let (road_end, _) = leg_pose(feed, v.at, to, reach(feed, to));
        let at = at
            + (start.0 - road_start) * (1. - 10. * t).max(0.) as f32
            + (end.0 - road_end) * (10. * t - 9.).max(0.) as f32;
        return (ground(feed, at), heading);
    }
    start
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

/// The ground track beside the passenger door, in the vehicle's local frame.
fn curb_pose(feed: &Feed, v: &ServiceVehicle, slot: usize, step: f32) -> Vec3 {
    curb_at(feed, v.role, pose(feed, v), slot, step)
}

fn curb_at(
    feed: &Feed,
    role: ServiceRole,
    (at, heading): (Vec3, f64),
    slot: usize,
    step: f32,
) -> Vec3 {
    let forward = Vec3::new(heading.cos() as f32, 0., heading.sin() as f32);
    let depth = if role == ServiceRole::Care { 0.2 } else { 0.7 };
    let queue = slot as f32 * 0.85;
    ground(
        feed,
        at - side(heading) * (1.15 + step * 1.8) + forward * (depth - (0.55 + 0.45 * step) * queue),
    )
}

pub(crate) struct Arrival {
    pub room: Id,
    pub minute: u64,
    pub curb: Vec3,
}

/// Carry the curb position over the snapshot where the simulation hands the
/// rider back to their own activity, including the care van's visit hold.
pub(crate) fn arrivals(
    feed: &Feed,
    next: &Frame,
    arrivals: &mut std::collections::HashMap<Id, Arrival>,
) {
    arrivals.retain(|&i, a| {
        next.minute >= a.minute && next.minute < a.minute + 2 && next.poses[i].room == a.room
    });
    for v in &feed.view.services {
        let (Some(to), Some(driver)) = (v.moving_to, v.driver) else {
            continue;
        };
        let minute = feed.view.poses[driver].end;
        if next.minute < minute || next.minute >= minute + 2 {
            continue;
        }
        let end = parked(feed, v.role, v.at, to);
        for (slot, &(i, alight, aboard)) in v.riders.iter().enumerate() {
            if aboard && next.poses[i].room == to && gets_off(v, alight, to) {
                arrivals.insert(
                    i,
                    Arrival {
                        room: to,
                        minute,
                        curb: curb_at(feed, v.role, end, slot, 1.),
                    },
                );
            }
        }
    }
}

pub(crate) fn rider_labels(feed: &Feed) -> impl Iterator<Item = (Vec3, String)> + '_ {
    feed.view.services.iter().filter_map(|v| {
        let mut at = None;
        let mut names = Vec::new();
        for &(i, _, _) in &v.riders {
            if let Some((point, _, _)) = rider_pose(feed, i) {
                at.get_or_insert(point);
                names.push(feed.data.people[i].name.as_str());
            }
        }
        at.map(|point| (point + Vec3::Y * 3., names.join(" · ")))
    })
}

/// Same occupancy decision for the resident figure and the head in the window.
fn seated(feed: &Feed, v: &ServiceVehicle, i: Id) -> bool {
    let Some(f) = moving(feed, v) else {
        return false;
    };
    if v.driver == Some(i) || v.crew.contains(&i) {
        return true;
    }
    let Some(&(_, alight, true)) = v.riders.iter().find(|r| r.0 == i) else {
        return false;
    };
    let to = v.moving_to.expect("moving service has a destination");
    let (board, exit) = curb_fraction(feed, v, to);
    f >= board && (!gets_off(v, alight, to) || exit == 0. || f < 1. - exit)
}

pub(crate) fn riding(feed: &Feed, i: Id) -> bool {
    feed.view.services.iter().any(|v| seated(feed, v, i))
}

pub(crate) fn rider_pose(feed: &Feed, i: Id) -> Option<(Vec3, Option<f64>, bool)> {
    let a = &feed.view.poses[i];
    for v in &feed.view.services {
        let (_, alight, aboard) = match v.riders.iter().find(|r| r.0 == i) {
            Some(&rider) => rider,
            None if seated(feed, v, i) => {
                let (at, heading) = pose(feed, v);
                return Some((at, Some(heading), false));
            }
            None => continue,
        };
        let slot = v.riders.iter().position(|r| r.0 == i)?;
        let (at, heading) = pose(feed, v);
        if let (true, Some(to), Some(f)) = (aboard, v.moving_to, moving(feed, v)) {
            let (board, exit) = curb_fraction(feed, v, to);
            let (step, direction) = if f < board {
                (1. - f / board, 1.)
            } else if exit > 0. && gets_off(v, alight, to) && f >= 1. - exit {
                ((f - (1. - exit)) / exit, -1.)
            } else {
                let seat = v.on_board().position(|j| j == i)?;
                let &(x, y, z) = seats(v.role).get(seat)?;
                let forward = Vec3::new(heading.cos() as f32, 0., heading.sin() as f32);
                return Some((
                    at - side(heading) * x + forward * z + Vec3::Y * y,
                    Some(heading),
                    false,
                ));
            };
            return Some((
                curb_pose(feed, v, slot, step as f32),
                Some(heading + direction * std::f64::consts::FRAC_PI_2),
                true,
            ));
        }
        if !aboard && v.moving_to.is_none() && a.room == v.at && a.act == sim_core::Act::Wait {
            return Some((curb_pose(feed, v, slot, 1.), Some(heading), false));
        }
    }
    None
}

// Only light the shuttle for a real upcoming departure with someone waiting.
fn boarding(v: &ServiceVehicle, minute: u64, at_stop: impl Fn(Id) -> bool) -> bool {
    v.role == ServiceRole::Shuttle
        && v.moving_to.is_none()
        && v.depart.is_some_and(|depart| minute < depart)
        && v.riders.iter().any(|r| !r.2 && at_stop(r.0))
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
        let occupants: Vec<_> = v.on_board().collect();
        for child in children.iter() {
            if let Ok((seat, mut seen)) = seats.get_mut(child) {
                *seen = if occupants.get(seat.0).is_some_and(|&i| seated(&feed, v, i)) {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
            if let Ok((load, mut seen)) = loads.get_mut(child) {
                let show = match load {
                    Load::Gear(gear) => v.gear.contains(gear),
                    Load::BoardingLamp => boarding(v, frame.minute, |i| {
                        frame.poses.get(i).is_some_and(|rider| {
                            rider.room == v.at && rider.act == sim_core::Act::Wait
                        })
                    }),
                };
                *seen = if show {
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
        let leg = feed.data.leg(c.from, c.to);
        let (at, heading) = leg_pose(&feed, c.from, c.to, (12. / leg.length()).min(0.35));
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
        if let Some(driver) = v.driver {
            let crew: Vec<_> = std::iter::once(driver)
                .chain(v.crew.iter().copied())
                .map(|i| d.people[i].name.as_str())
                .collect();
            line += &format!(" · crew: {}", crew.join(", "));
        }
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

const CAPTURE_SPAN: f32 = 38.;
const CAPTURE_LIMIT: f64 = 25.;
const CAPTURE_PATH: &str = "target/resident.png";

#[derive(Default)]
pub(crate) struct Capture {
    began: Option<f64>,
    requested: bool,
}

pub(crate) fn capture(
    mut commands: Commands,
    mut state: Local<Capture>,
    time: Res<Time<Real>>,
    feed: Res<Feed>,
    mut view: ResMut<super::View>,
    camera: Single<(&Camera, &GlobalTransform), With<super::pip::MainCam>>,
    bodies: Query<(&Body, &Transform, &Visibility, &Children)>,
    scenes: Query<&SceneInstance>,
    spawner: Res<SceneSpawner>,
    mut exit: MessageWriter<AppExit>,
) {
    let args: Vec<_> = std::env::args().collect();
    let Some(stage) = super::arg_after(&args, "--capture-transport") else {
        return;
    };
    let role = match stage {
        "care-busy" => ServiceRole::Care,
        "works" => ServiceRole::Works,
        _ => ServiceRole::Shuttle,
    };
    let minute = feed.view.minute;
    let Some(vehicle) = feed
        .view
        .services
        .iter()
        .find(|v| v.role == role && v.driver.is_some())
    else {
        eprintln!("Transport capture stage missing: {stage} at minute {minute}");
        exit.write(AppExit::error());
        return;
    };
    let now = time.elapsed_secs_f64();
    let elapsed = now - *state.began.get_or_insert(now);
    if state.requested {
        if elapsed >= CAPTURE_LIMIT {
            eprintln!("Transport renderer did not return an image: {stage} at minute {minute}");
            exit.write(AppExit::error());
        }
        return;
    }

    let (at, _) = pose(&feed, vehicle);
    let target = at + Vec3::Y;
    view.follow = false;
    view.ferry = None;
    view.aim = target;
    view.focus = target;
    view.zoom = CAPTURE_SPAN;
    view.span = CAPTURE_SPAN;
    let driver = vehicle.driver.unwrap();
    if view.selected != driver || !view.inspect {
        view.selected = driver;
        view.inspect = true;
        let _ = feed.input.try_send(super::Cmd::Select(driver));
    }

    let (camera, transform) = camera.into_inner();
    let framed = camera.logical_viewport_size().is_some_and(|size| {
        camera
            .world_to_viewport(transform, target)
            .is_ok_and(|point| ((point - size * 0.5) / size).abs().max_element() < 0.05)
    });
    let model_ready = bodies
        .iter()
        .any(|(body, transform, visibility, children)| {
            body.0 == role
                && *visibility != Visibility::Hidden
                && transform.translation.distance(at) < 0.1
                && children.iter().any(|child| {
                    scenes
                        .get(child)
                        .is_ok_and(|instance| spawner.instance_is_ready(**instance))
                })
        });
    if elapsed >= CAPTURE_LIMIT {
        let outcome = if framed {
            "vehicle model did not load"
        } else {
            "camera miss"
        };
        eprintln!("Transport capture {outcome}: {stage} at minute {minute}");
        exit.write(AppExit::error());
        return;
    }
    if elapsed < 1. || !framed || !model_ready {
        return;
    }

    // The role is the stable ID of each vehicle in the service fleet.
    let sample = serde_json::json!({
        "vehicle_id": role as usize,
        "driver": driver,
        "minute": minute,
        "target": target.to_array(),
        "span": CAPTURE_SPAN,
    });
    println!("Transport capture requested {sample}");
    state.requested = true;
    state.began = Some(now);
    commands.spawn(Screenshot::primary_window()).observe(
        move |shot: On<ScreenshotCaptured>, mut exit: MessageWriter<AppExit>| {
            let saved = shot
                .image
                .clone()
                .try_into_dynamic()
                .map_err(|e| e.to_string())
                .and_then(|image| {
                    image
                        .to_rgb8()
                        .save(CAPTURE_PATH)
                        .map_err(|e| e.to_string())
                });
            match saved {
                Ok(()) => {
                    println!("Transport capture saved {sample}");
                    exit.write(AppExit::Success);
                }
                Err(error) => {
                    eprintln!("Transport capture image save failed: {error}");
                    exit.write(AppExit::error());
                }
            }
        },
    );
}

#[cfg(test)]
mod boarding_tests {
    use super::*;

    #[test]
    fn shuttle_lamp_only_lights_for_waiting_riders_before_departure() {
        let mut vehicle = ServiceVehicle {
            role: ServiceRole::Shuttle,
            at: 1,
            from: 1,
            moving_to: None,
            driver: Some(2),
            crew: vec![],
            riders: vec![],
            gear: vec![],
            goal: Some(3),
            depart: Some(120),
            status: String::new(),
        };
        let at_stop = |id| id == 4;
        assert!(!boarding(&vehicle, 119, at_stop));
        vehicle.riders.push((4, 3, false));
        assert!(!boarding(&vehicle, 119, |_| false));
        assert!(boarding(&vehicle, 119, at_stop));
        assert!(!boarding(&vehicle, 120, at_stop));
        vehicle.moving_to = Some(3);
        assert!(!boarding(&vehicle, 119, at_stop));
        vehicle.moving_to = None;
        vehicle.riders[0].2 = true;
        assert!(!boarding(&vehicle, 119, at_stop));
    }
}
