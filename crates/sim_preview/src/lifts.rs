//! The stand's pickups and whoever is in them (`sim_core::lifts`).
//!
//! The island says where each truck is, where it stands for someone and
//! which place in it each rider has. This draws that: the truck on the
//! road with its nose up the hill it is climbing, the walker going round
//! to the tailgate and over it, and the bed full of people sitting with
//! their backs to the sides.
use super::{bridge::Feed, ground_walker, scene::world};
use bevy::prelude::*;
use sim_core::lifts::{self, LiftPose, Phase, Run};
use sim_core::{Act, Payload};

/// The road pickup, assets/blender-road-pickup.py. Its nose is along +Z
/// and its origin is on the ground under the back of the cab.
const MODEL: &str = "models/tango/transport/road_pickup.glb#Scene0";
/// Where the axles are from the origin, metres forward.
const AXLES: [f32; 2] = [2.05, -1.55];

#[derive(Component)]
pub(crate) struct Pickup(usize);

fn ground(feed: &Feed, at: Vec3) -> Vec3 {
    // The road as built, or the turf as drawn: wheels set on the true
    // ground would be under either in a hollow.
    let walked = crate::roadbed::stand(feed, ground_walker(feed, at));
    walked.with_y(walked.y.max(crate::roadbed::ground(feed, at.x as f64, at.z as f64)))
}

/// The drive truck `slot` is on now, if it is on one.
fn run_of(feed: &Feed, slot: usize) -> Option<&Run> {
    let f = &feed.view;
    let driver = f.trucks.get(slot)?.driver?;
    let t = f.visual_time();
    f.lift_runs
        .iter()
        .rev()
        .find(|r| r.truck == slot && r.driver == driver && r.planned && t >= r.start as f64 && t <= r.end as f64 + 0.01)
}

/// Where a truck is, the way it points and how far its nose is up.
fn stance(feed: &Feed, slot: usize) -> Option<(Vec3, f64, f32, bool)> {
    let f = &feed.view;
    let truck = f.trucks.get(slot)?;
    let t = f.visual_time();
    let (point, heading, moving) = match run_of(feed, slot) {
        Some(run) => {
            let (point, heading) = run.truck(&feed.data, t);
            (point, heading, run.moving(t))
        }
        None => {
            let (point, heading) = lifts::bay(&feed.data, truck.parked, truck.bay);
            (point, heading, false)
        }
    };
    let at = ground(feed, world(point));
    let along = Vec3::new(heading.cos() as f32, 0., heading.sin() as f32);
    let [front, rear] = AXLES.map(|a| ground(feed, at + along * a).y);
    let pitch = ((front - rear) / (AXLES[0] - AXLES[1])).clamp(-0.5, 0.5).atan();
    Some((at.with_y((front + rear) / 2. - (AXLES[0] + AXLES[1]) / 2. * pitch.tan()), heading, pitch, moving))
}

pub(crate) fn update(
    mut commands: Commands,
    server: Res<AssetServer>,
    time: Res<Time>,
    feed: Res<Feed>,
    mut trucks: Query<(&Pickup, &mut Transform, &mut Visibility)>,
) {
    let have = trucks.iter().count();
    for slot in have..feed.view.trucks.len() {
        commands.spawn((Pickup(slot), SceneRoot(server.load(MODEL)), Transform::default(), Visibility::Hidden));
    }
    let now = time.elapsed_secs();
    for (Pickup(slot), mut tr, mut visibility) in &mut trucks {
        let Some((at, heading, pitch, moving)) = stance(&feed, *slot) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        // An old engine shakes the whole truck a little, and the road more.
        let running = feed.view.trucks[*slot].driver.is_some();
        let s = *slot as f32;
        let shake = if moving {
            0.018 * (now * 11. + s).sin() + 0.012 * (now * 5.3 + s * 2.).sin()
        } else if running {
            0.006 * (now * 23. + s).sin()
        } else {
            0.
        };
        let roll = if moving { 0.012 * (now * 3.7 + s).sin() } else { 0. };
        tr.translation = at + Vec3::Y * shake;
        tr.rotation = Quat::from_rotation_y((std::f64::consts::FRAC_PI_2 - heading) as f32)
            * Quat::from_rotation_x(-pitch)
            * Quat::from_rotation_z(roll);
        *visibility = Visibility::Inherited;
    }
}

fn pose_of(feed: &Feed, i: usize) -> Option<(&Run, LiftPose)> {
    let f = &feed.view;
    if f.lift_runs.is_empty() {
        return None;
    }
    let a = f.poses.get(i)?;
    if a.act != Act::Travel {
        return None;
    }
    let (run, pose) = lifts::pose_in(&f.lift_runs, &feed.data, i, f.visual_time())?;
    let theirs = run.from == a.room
        && run.to == a.target
        && (run.driver == i && run.start == a.start || run.stops.iter().any(|s| s.who == i && s.began == a.start));
    theirs.then_some((run, pose))
}

/// Where someone with a place in a truck stands or sits, the way they
/// face, how far onto the seat they are, and whether their feet are
/// walking. The point is on the ground under them.
pub(crate) fn rider(feed: &Feed, i: usize) -> Option<(Vec3, f64, f32, bool)> {
    let (run, pose) = pose_of(feed, i)?;
    let seated = match pose.phase {
        Phase::Walking => 0.,
        Phase::Climbing => pose.phase_t as f32,
        Phase::Riding => 1.,
        Phase::Down => 1. - pose.phase_t as f32,
    };
    let at = world(pose.person);
    let at = if seated > 0. {
        // On the truck, at the height the truck is standing at.
        let base = stance(feed, run.truck).map_or_else(|| ground(feed, world(pose.truck)).y, |(at, ..)| at.y);
        at.with_y(base)
    } else {
        ground(feed, at)
    };
    Some((at, pose.facing, seated * seated * (3. - 2. * seated), pose.phase == Phase::Walking))
}

/// How high the place is that they are on or climbing to, and whether
/// it is one to stand in: the height is then for the feet, not the hips.
pub(crate) fn seat(feed: &Feed, i: usize) -> Option<(f32, bool)> {
    let (_, pose) = pose_of(feed, i)?;
    (pose.phase != Phase::Walking).then(|| (lifts::seat_offset(pose.seat)[2] as f32, lifts::stands(pose.seat)))
}

/// Leg pitch for someone in a truck: knees up in the cab, legs out along
/// the boards in the bed, one leg over the tailgate on the way in or out.
pub(crate) fn leg(feed: &Feed, i: usize, side: f32) -> Option<f32> {
    let (_, _, seated, walking) = rider(feed, i)?;
    if walking {
        return None;
    }
    let (_, pose) = pose_of(feed, i)?;
    let sit = if pose.seat < 2 {
        -1.15
    } else if lifts::stands(pose.seat) {
        0.
    } else {
        -1.45
    };
    let over = match pose.phase {
        Phase::Climbing | Phase::Down if side > 0. => -1.1 * (std::f32::consts::PI * seated).sin(),
        _ => 0.,
    };
    Some(sit * seated + over)
}

/// Arm pitch: the driver's hands on the wheel, a climber's on the
/// tailgate; `None` leaves the arms to whatever else moves them.
pub(crate) fn arm(feed: &Feed, i: usize) -> Option<f32> {
    let (_, pose) = pose_of(feed, i)?;
    match pose.phase {
        Phase::Riding if pose.seat == 0 => Some(-1.05),
        // Hands on the roof rack.
        Phase::Riding if lifts::stands(pose.seat) => Some(-1.3),
        Phase::Climbing | Phase::Down => Some(-0.3 - 0.9 * (std::f32::consts::PI * pose.phase_t as f32).sin()),
        _ => None,
    }
}

/// Whoever a story about a lift should be watched through: the driver
/// while the truck is still on the road.
pub(crate) fn story_subject(frame: &crate::bridge::Frame, event: &sim_core::Event) -> Option<usize> {
    let Payload::Lift { serial } = event.payload else { return None };
    frame
        .lift_runs
        .iter()
        .any(|r| r.serial == serial && !r.settled && frame.minute < r.end)
        .then_some(event.actor)
}

/// A line for under the picture of someone in or driving a truck.
pub(crate) fn caption(feed: &Feed, i: usize) -> Option<String> {
    let (run, pose) = pose_of(feed, i)?;
    let d = &feed.data;
    let first = |who: usize| d.people[who].name.split_whitespace().next().unwrap_or("").to_owned();
    let t = feed.view.visual_time();
    let far = if d.rooms[run.from].parent == run.to { run.from } else { run.to };
    let road = format!("the {} road", d.rooms[far].name.trim_start_matches("The "));
    let riders = run.riders_at(t);
    let driver = first(run.driver);
    Some(if let (_, Some(k)) = run.frac_at(t) {
        let s = &run.stops[k];
        match s.answer {
            lifts::Answer::Aboard => format!("{driver} has stopped the truck for {}.", first(s.who)),
            _ => format!("{driver} has stopped the truck. {} is waving it on.", first(s.who)),
        }
    } else if run.driver == i {
        match riders {
            0 => format!("{driver} is driving {road}."),
            1 => format!("{driver} is driving {road} with one in the truck."),
            n => format!("{driver} is driving {road} with {n} in the truck."),
        }
    } else if pose.phase == Phase::Walking && t < run.arrives() {
        format!("{} is walking {road}. {driver}'s truck is coming up behind.", first(i))
    } else if pose.seat == 1 {
        format!("{} has the front seat of {driver}'s truck.", first(i))
    } else {
        format!("{} is in the back of {driver}'s truck with {}.", first(i), match riders.saturating_sub(1) {
            0 => "the spare wheel".to_string(),
            1 => "one other".to_string(),
            n => format!("{n} others"),
        })
    })
}
