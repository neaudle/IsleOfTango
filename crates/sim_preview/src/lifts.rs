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

impl Pickup {
    pub(crate) fn slot(&self) -> usize {
        self.0
    }
}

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

/// What the back wheels throw: a handful of lumps a truck, each on its
/// own short arc, round and round while the wheels turn.
#[derive(Component)]
pub(crate) struct Clod(usize, usize);
const CLODS: usize = 14;

/// Everyone leans in together, lets off, and leans in again. One when
/// the weight is on, nought between heaves.
pub(crate) fn heave(now: f32) -> f32 {
    let beat = (now * std::f32::consts::TAU / 1.9).sin().max(0.);
    beat * beat
}

/// The bot's bumper on a tailgate: which drive, and how far its pushing
/// has got toward the truck coming out, nought to one.
static SHOVE: std::sync::Mutex<Option<(u32, f32)>> = std::sync::Mutex::new(None);

pub(crate) fn set_shove(shove: Option<(u32, f32)>) {
    *SHOVE.lock().unwrap() = shove;
}

fn shove(serial: u32) -> f32 {
    SHOVE.lock().unwrap().filter(|(s, _)| *s == serial).map_or(0., |(_, done)| done)
}

/// A truck in a soft place right now: its drive, the ground under the
/// back of its cab, the way it points, and whether its wheels are
/// turning (someone is at the wheel) or it is being pushed dead.
pub(crate) fn bogged(feed: &Feed) -> Vec<(u32, Vec3, f64, bool)> {
    let t = feed.view.visual_time();
    (0..feed.view.trucks.len())
        .filter_map(|slot| {
            let run = run_of(feed, slot)?;
            let bog = run.bogged(t).filter(|b| b.aid.is_none() && b.stuck(t) && t >= b.at + lifts::BOG_DOWN)?;
            let (at, heading, ..) = stance(feed, slot)?;
            Some((run.serial, at, heading, bog.driven(run.driver)))
        })
        .collect()
}

/// A crew down in the road about the bot: whether hands are on it yet,
/// and whether they have got it out.
pub(crate) fn aid(feed: &Feed) -> Option<(bool, bool)> {
    let t = feed.view.visual_time();
    let serial = feed.view.rover_mired.as_ref()?.help?;
    let run = feed.view.lift_runs.iter().find(|r| r.serial == serial)?;
    let b = run.bog.as_ref().filter(|b| b.aid.is_some() && !b.left)?;
    Some((t >= b.at + lifts::BOG_DOWN, t >= b.at + b.hold - lifts::BOG_UP))
}

/// Every pickup as a box on the ground, for whatever must not drive or
/// roll through one.
pub(crate) fn footprints(feed: &Feed) -> Vec<crate::scene::Footprint> {
    (0..feed.view.trucks.len())
        .filter_map(|slot| {
            let (at, heading, ..) = stance(feed, slot)?;
            let along = Vec3::new(heading.cos() as f32, 0., heading.sin() as f32);
            Some(crate::scene::Footprint { centre: at + along * 0.25, yaw: (std::f64::consts::FRAC_PI_2 - heading) as f32, half: Vec2::new(0.98, 2.75) })
        })
        .collect()
}

pub(crate) fn update(
    mut commands: Commands,
    server: Res<AssetServer>,
    time: Res<Time>,
    feed: Res<Feed>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut paints: Local<Option<[Handle<StandardMaterial>; 2]>>,
    mut trucks: Query<(&Pickup, &mut Transform, &mut Visibility), Without<Clod>>,
    mut clods: Query<(&Clod, &mut Transform, &mut Visibility, &mut MeshMaterial3d<StandardMaterial>), Without<Pickup>>,
) {
    let have = trucks.iter().count();
    if have < feed.view.trucks.len() {
        let [mud, _] = paints.get_or_insert_with(|| {
            [Color::srgb(0.2, 0.15, 0.1), Color::srgb(0.93, 0.95, 0.97)].map(|base_color| materials.add(StandardMaterial { base_color, perceptual_roughness: 0.95, ..default() }))
        });
        let lump = meshes.add(Sphere::new(1.).mesh().ico(1).unwrap());
        for slot in have..feed.view.trucks.len() {
            commands.spawn((Pickup(slot), SceneRoot(server.load(MODEL)), Transform::default(), Visibility::Hidden));
            for n in 0..CLODS {
                commands.spawn((Clod(slot, n), Mesh3d(lump.clone()), MeshMaterial3d(mud.clone()), Transform::default(), Visibility::Hidden));
            }
        }
    }
    let now = time.elapsed_secs();
    let t = feed.view.visual_time();
    for (Clod(slot, n), mut tr, mut visibility, mut paint) in &mut clods {
        *visibility = Visibility::Hidden;
        let Some(run) = run_of(&feed, *slot) else { continue };
        let Some(bog) = run.bogged(t).filter(|b| b.stuck(t) && b.driven(run.driver)) else { continue };
        let (Some((at, heading, ..)), Some(paints)) = (stance(&feed, *slot), paints.as_ref()) else { continue };
        paint.0 = paints[usize::from(bog.snow)].clone();
        let along = Vec3::new(heading.cos() as f32, 0., heading.sin() as f32);
        let right = Vec3::new(heading.sin() as f32, 0., -heading.cos() as f32);
        // Off the back of one rear wheel or the other, up and away.
        let k = *n as f32;
        let side = if n % 2 == 0 { -1. } else { 1. };
        let life = 0.55 + 0.06 * (k * 1.7).sin();
        let age = (now / life + k * 0.37).fract();
        let s = age * life;
        let wild = (k * 2.3).sin();
        let fly = -along * (2.6 + 0.9 * wild) * s + right * side * (0.25 + 0.3 * (k * 0.9).cos()) * s + Vec3::Y * ((3.4 + 0.8 * (k * 3.1).cos()) * s - 4.9 * s * s);
        tr.translation = at + along * (AXLES[1] - 0.3) + right * side * 0.78 + Vec3::Y * 0.12 + fly;
        tr.scale = Vec3::splat((0.05 + 0.025 * wild.abs()) * (1. - 0.5 * age));
        *visibility = Visibility::Inherited;
    }
    for (Pickup(slot), mut tr, mut visibility) in &mut trucks {
        let Some((mut at, heading, mut pitch, moving)) = stance(&feed, *slot) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        // In a soft place the back end is down, and it rocks forward
        // with every heave and settles back. With the bot behind it too
        // it starts to creep.
        if let Some((run, bog)) = run_of(&feed, *slot).and_then(|r| r.bogged(t).filter(|b| b.aid.is_none()).map(|b| (r, b))) {
            let into = ((t - bog.at) / 0.03).clamp(0., 1.) as f32;
            let out = (((bog.at + bog.hold - lifts::BOG_UP - t) / 0.02).clamp(0., 1.)) as f32;
            let deep = into * out;
            let pushed = if t >= bog.at + lifts::BOG_DOWN { heave(crate::tempo::beat()) } else { 0. };
            let gain = shove(run.serial);
            let along = Vec3::new(heading.cos() as f32, 0., heading.sin() as f32);
            at += along * deep * (0.09 * pushed + gain * (0.35 + 0.1 * pushed)) - Vec3::Y * 0.17 * deep;
            pitch += deep * (0.085 - 0.02 * pushed);
        }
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
        Phase::Walking | Phase::Pushing | Phase::Sprawled | Phase::Watching | Phase::Fetching => 0.,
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
    (!matches!(pose.phase, Phase::Walking | Phase::Pushing | Phase::Sprawled | Phase::Watching | Phase::Fetching)).then(|| (lifts::seat_offset(pose.seat)[2] as f32, lifts::stands(pose.seat)))
}

/// How far over someone pushing is, and how far their hips have come
/// down: thrown forward from the feet with the heave, or flat in the
/// road after the truck went and then up on their hands.
pub(crate) fn lean(feed: &Feed, i: usize, now: f32, hip: f32) -> Option<(f32, f32)> {
    let (run, pose) = pose_of(feed, i)?;
    match pose.phase {
        // Down to a thing that comes up to the knee.
        Phase::Pushing if run.bog.as_ref().is_some_and(|b| b.aid.is_some()) => Some((0.9 + 0.12 * heave(now), -0.05 * hip)),
        // The figure turns about its feet: a plank from heel to shoulder.
        Phase::Pushing => Some((0.6 + 0.15 * heave(now), -0.015 * hip)),
        Phase::Sprawled => {
            let u = pose.phase_t as f32;
            let down = (u / 0.16).min(1.);
            let up = ((u - 0.72) / 0.28).clamp(0., 1.);
            let flat = down * down * (1. - up * up * (3. - 2. * up));
            Some((0.6 + (1.5 - 0.6) * flat, hip * (0.12 * flat - 0.015)))
        }
        // Bent from the feet over a thing in the road, knees giving.
        Phase::Fetching => {
            let down = crate::tailgate::stoop(feed, i).unwrap_or(0.);
            Some((1.05 * down, hip * 0.05 * down))
        }
        _ => None,
    }
}

/// Leg pitch for someone in a truck: knees up in the cab, legs out along
/// the boards in the bed, one leg over the tailgate on the way in or out.
pub(crate) fn leg(feed: &Feed, i: usize, side: f32) -> Option<f32> {
    let (_, _, seated, walking) = rider(feed, i)?;
    if walking {
        return None;
    }
    let (_, pose) = pose_of(feed, i)?;
    match pose.phase {
        // One leg driving from behind, the other bent under the weight.
        Phase::Pushing => return Some(if side > 0. { 0.04 } else { -0.38 }),
        Phase::Sprawled => return Some(0.12 * side),
        Phase::Watching => return None,
        Phase::Fetching => return Some(-0.5 * crate::tailgate::stoop(feed, i).unwrap_or(0.)),
        _ => {}
    }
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
        // Both hands flat on the tailgate, out in front of the chest.
        Phase::Pushing => Some(-0.95),
        Phase::Sprawled => Some(-2.3),
        // Both hands down to it, then up under it.
        Phase::Fetching => Some(-0.5 - 0.6 * crate::tailgate::stoop(feed, i).unwrap_or(0.)),
        Phase::Walking if crate::tailgate::carrying(feed, i) => Some(-1.0),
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
    Some(if let Some(bog) = run.bogged(t) {
        let stuff = if bog.snow { "a drift" } else { "the mud" };
        if bog.aid.is_some() {
            match bog.hands.len() {
                1 => format!("{driver} has stopped the truck to shove the delivery bot out of {stuff}."),
                n => format!("{driver} has stopped the truck. {n} are down in the road getting the delivery bot out of {stuff}."),
            }
        } else if !bog.stuck(t) {
            format!("{driver}'s truck is out of {stuff}.")
        } else if bog.driven(run.driver) {
            match bog.hands.len() {
                1 => format!("{driver}'s truck is down in {stuff}. {} is pushing.", first(bog.hands[0])),
                n => format!("{driver}'s truck is down in {stuff}. {n} are pushing."),
            }
        } else {
            format!("{driver}'s truck is down in {stuff}. {driver} is pushing it alone.")
        }
    } else if let Some(x) = run.fetching(t) {
        let what = lifts::bundle(d, x.resource);
        match x.found {
            None if x.who == run.driver => format!("A {what} went off the back of {driver}'s truck. {driver} has gone back for it."),
            None => format!("A {what} went off the back of {driver}'s truck. {} has gone back for it.", first(x.who)),
            Some(_) => format!("{driver} has stopped the truck for a {what} lying in the road."),
        }
    } else if let (_, Some(k)) = run.frac_at(t) {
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
