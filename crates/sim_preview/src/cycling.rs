//! Bicycles as they are seen.
//!
//! The island says whose bicycle stands where, who is on which stretch
//! with one and how that ride goes, second by second (`sim_core::cycling`):
//! the walk out to it, a leg over, the speed down every few metres of the
//! way, the brakes, the hills pushed up, and whether the tyres let go.
//! This draws that. A parked bicycle leans by its door or stands in its
//! row. A ridden one leans into the bend it is in by as much as its speed
//! and the bend ask for, its wheels turn with the road, its bars follow
//! the bend and its cranks go round while the rider is pedalling, with
//! the rider's legs.
//!
//! When the tyres let go it is played at the pace of bodies, whatever
//! speed the island's clock is running at. The bicycle goes down on its
//! side and slides the way it was going until the road stops it, front
//! wheel still turning. The rider is given the speed they had, by the
//! same bodies everything else on the island is pushed with (`tumble`):
//! enough of it and they are on the road too; less and they run out of
//! it. Then they go over to the bicycle and stand it up, unless somebody
//! who saw gets there first, and ride after where the island has them.
//!
//! Nothing here decides anything.
use crate::bridge::*;
use crate::world;
use bevy::gltf::GltfMaterialName;
use bevy::prelude::*;
use bevy::scene::SceneInstanceReady;
use sim_core::cycling::{Lay, Phase, Pose, Slip, Spill};
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Mutex;

const FRAME: &str = "models/tango/transport/bicycle_frame.glb#Scene0";
const FORK: &str = "models/tango/transport/bicycle_fork.glb#Scene0";
const WHEEL: &str = "models/tango/transport/bicycle_wheel.glb#Scene0";
const CRANK: &str = "models/tango/transport/bicycle_crank.glb#Scene0";
const BOARD: &str = "models/tango/transport/bicycle_board.glb#Scene0";

/// The model's own measures, metres, in its frame: +Z forward, +Y up,
/// +X to the rider's left, the origin on the ground under the cranks.
const WHEEL_R: f32 = 0.34;
const REAR_AXLE: Vec3 = Vec3::new(0., 0.34, -0.46);
const FRONT_AXLE: Vec3 = Vec3::new(0., 0.34, 0.62);
const CRANKS: Vec3 = Vec3::new(0., 0.29, -0.02);
const HEAD: Vec3 = Vec3::new(0., 0.70, 0.41);
/// How far the steering axis leans back from upright, radians.
const RAKE: f32 = 0.3028;
/// How far behind the cranks the saddle is, and how high.
const SADDLE_BACK: f32 = 0.25;
pub(crate) const SADDLE: f32 = 0.95;
/// Metres of road for one turn of the cranks.
const GEAR: f32 = 4.6;
/// A spill older than this many island minutes is over, seen or not.
const STALE: f64 = 3.;
/// Real seconds one island minute lasts while stories play.
const SECONDS_A_MINUTE: f64 = 6.;

#[derive(Component)]
pub(crate) struct Cycle {
    k: usize,
    fork: Entity,
    front: Entity,
    rear: Entity,
    crank: Entity,
}

#[derive(Component)]
pub(crate) struct Board(usize);

/// What a rider is doing this frame, for everything that draws them.
#[derive(Clone, Copy)]
struct Now {
    pose: Pose,
    /// Radians the cranks have turned.
    crank: f32,
    /// A foot put down for a moment: which side, and how far down.
    dab: Option<(f32, f32)>,
    size: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    /// Bike and rider parting company.
    Go,
    /// The bike lies where it stopped; the rider is getting to it.
    Fetch,
    /// Being stood up: seconds.
    Lift(f32),
    /// Riding after where the island has them.
    Back,
    Released,
}

struct Run {
    serial: u32,
    who: usize,
    k: usize,
    helper: Option<usize>,
    down: bool,
    seen: f64,
    clock: f32,
    stage: Stage,
    /// The bicycle: where, which way it points (the island's heading),
    /// how far over it is and how fast it is still sliding.
    bike: Vec3,
    heading: f32,
    roll: f32,
    side: f32,
    slide: Vec3,
    spin: f32,
    wheel: f32,
    /// The rider, while nothing else has them.
    rider: Vec3,
    face: f32,
    seated: f32,
    riding: bool,
    /// What is still to be asked of the bodies.
    push: Option<Vec3>,
    called: bool,
    behind: f32,
    done: bool,
}

static NOW: Mutex<Option<HashMap<usize, Now>>> = Mutex::new(None);
static RUNS: Mutex<Option<HashMap<u32, Run>>> = Mutex::new(None);
static HELD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(u32::MAX);

/// Hold every spill at this many seconds in, for a rehearsed still.
pub(crate) fn hold(seconds: f32) {
    HELD.store(seconds.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

static AHEAD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Show every bicycle this many seconds past the minute, for a still.
pub(crate) fn ahead(seconds: f32) {
    AHEAD.store(seconds.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

/// The island's clock as bicycles are drawn by it, minutes.
fn clock(feed: &Feed) -> f64 {
    feed.view.visual_time() + f64::from(f32::from_bits(AHEAD.load(std::sync::atomic::Ordering::Relaxed))) / 60.
}

fn held() -> Option<f32> {
    let held = f32::from_bits(HELD.load(std::sync::atomic::Ordering::Relaxed));
    (!held.is_nan()).then_some(held)
}

fn ss(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn ground(feed: &Feed, p: Vec3) -> Vec3 {
    crate::roadbed::stand(feed, crate::ground_walker(feed, p))
}

fn dir(heading: f32) -> Vec3 {
    Vec3::new(heading.cos(), 0., heading.sin())
}

/// How big a bicycle someone has: children ride small ones.
fn size(feed: &Feed, owner: usize) -> f32 {
    match feed.data.people[owner].age {
        0..=9 => 0.66,
        10..=12 => 0.76,
        13..=15 => 0.88,
        _ => 1.,
    }
}

fn lay_of(feed: &Feed, k: usize) -> Option<(&sim_core::cycling::OnLeg, &Lay)> {
    let leg = feed.view.bikes.get(k)?.leg.as_ref()?;
    let lay = feed.view.bike_lays.get(k)?.as_deref()?;
    Some((leg, lay))
}

/// Seconds into its stretch a bicycle is drawn at. Two pushed along
/// together left in the same minute at the same pace: one is drawn a
/// bicycle's length behind the other and not inside it.
fn seconds_in(feed: &Feed, k: usize, leg: &sim_core::cycling::OnLeg) -> f64 {
    let lag = if leg.pushed.is_some() { (k % 3) as f64 * 1.7 } else { 0. };
    (clock(feed) - leg.start as f64) * 60. - lag
}

/// Where the island has a bicycle and its rider now.
fn island(feed: &Feed, k: usize) -> Option<Pose> {
    let (leg, lay) = lay_of(feed, k)?;
    Some(lay.pose(leg, seconds_in(feed, k, leg)))
}

impl Run {
    fn new(feed: &Feed, s: &Spill, began: f64) -> Option<Self> {
        let heading = s.heading[1].atan2(s.heading[0]) as f32;
        let at = ground(feed, world(s.place));
        // A bicycle that loses its front wheel in a bend goes down on the
        // inside of it and slides on along the way it was going.
        let side = f32::from(s.lost.side);
        Some(Run {
            serial: s.serial,
            who: s.who,
            k: s.bike,
            helper: s.helper,
            down: s.lost.slip == Slip::Down,
            seen: began,
            clock: 0.,
            stage: Stage::Go,
            bike: at,
            heading,
            roll: 0.,
            side,
            slide: dir(heading) * s.lost.speed,
            spin: -side * (1.2 + 0.25 * s.lost.speed),
            wheel: 0.,
            rider: at,
            face: heading,
            seated: 0.,
            riding: false,
            push: Some(dir(heading) * s.lost.speed.clamp(1.6, 6.)),
            called: false,
            behind: 0.,
            done: false,
        })
    }

    /// Where someone stands to pick it up: on the wheels' side of it.
    fn beside(&self) -> Vec3 {
        let h = self.heading;
        self.bike + Vec3::new(-h.sin(), 0., h.cos()) * (0.55 * self.side)
    }

    fn step_once(&mut self, feed: &Feed, h: f32, stooping: bool, busy: bool) {
        self.clock += h;
        match self.stage {
            Stage::Go => {
                // Over onto its side in about a third of a second, then
                // sliding until the road has taken the speed out of it.
                self.roll = self.side * 1.42 * ss(0., 0.38, self.clock);
                let speed = self.slide.length();
                if speed > 0.02 {
                    let slow = (5.5 * h).min(speed);
                    self.slide *= (speed - slow) / speed;
                    self.bike = ground(feed, self.bike + self.slide * h);
                    self.heading += self.spin * h * (speed / 4.).min(1.);
                    self.wheel += speed * h / WHEEL_R;
                }
                // The front wheel goes on turning in the air for a while.
                self.wheel += 6. * h * (-0.5 * self.clock).exp();
                if speed <= 0.02 && self.clock > 0.9 {
                    self.rider = self.beside();
                    self.stage = Stage::Fetch;
                }
            }
            Stage::Fetch => {
                self.wheel += 6. * h * (-0.5 * self.clock).exp();
                self.rider = self.beside();
                // Whoever bends to it first has it; and nobody waits for
                // ever on a body that has gone elsewhere.
                if stooping || (!busy && self.clock > 2.5) || self.clock > 26. {
                    self.stage = Stage::Lift(0.);
                }
            }
            Stage::Lift(t) => {
                self.roll = self.side * 1.42 * (1. - ss(0.15, 1.1, t));
                self.stage = if t >= 1.1 && (!busy || t > 9.) { Stage::Back } else { Stage::Lift(t + h) };
            }
            Stage::Back => {
                self.riding = true;
                self.roll = 0.;
                self.seated = (self.seated + h / 0.8).min(1.);
                let Some(pose) = island(feed, self.k).filter(|p| p.phase != Phase::WalkIn && p.phase != Phase::WalkOut) else {
                    // The stretch is over: they are wherever it ended.
                    self.stage = Stage::Released;
                    return;
                };
                let to = ground(feed, world(pose.bike));
                let gap = (to - self.bike).with_y(0.);
                let far = gap.length();
                let rate = match feed.view.speed {
                    0 | u32::MAX => 1.,
                    speed => speed.min(20) as f32,
                };
                let pace = (2.5 + 3. * self.seated) * rate.max(1.);
                if far > 90. || far <= pace * h + 0.3 {
                    self.stage = Stage::Released;
                    return;
                }
                let way = gap / far;
                let step = pace * h;
                self.bike = ground(feed, self.bike + way * step);
                self.wheel += step / WHEEL_R;
                let want = way.z.atan2(way.x);
                let turn = (want - self.heading + PI).rem_euclid(TAU) - PI;
                self.heading += turn * (8. * h).min(1.);
                self.rider = self.bike - dir(self.heading) * SADDLE_BACK * self.seated + (self.beside() - self.bike) * (1. - self.seated);
                self.face = self.heading;
            }
            Stage::Released => {}
        }
        self.done = self.stage == Stage::Released;
    }
}

/// Everything played this frame. Runs before anything asks where anybody
/// is drawn.
pub fn run(feed: Res<Feed>) {
    play(&feed);
    let mut now: HashMap<usize, Now> = HashMap::new();
    let overridden: Vec<usize> = RUNS.lock().ok().and_then(|r| r.as_ref().map(|r| r.values().filter(|r| !r.done).map(|r| r.k).collect())).unwrap_or_default();
    for (k, bike) in feed.view.bikes.iter().enumerate() {
        let Some((leg, lay)) = lay_of(&feed, k) else { continue };
        if overridden.contains(&k) {
            continue;
        }
        let pose = lay.pose(leg, seconds_in(&feed, k, leg));
        // A foot down where the front wheel wandered, for a second or two.
        let dab = lay.run.lost.filter(|l| l.slip == Slip::Dab).and_then(|l| {
            let since = (pose.seconds - l.seconds) / lay.stretch(leg) as f32;
            (pose.phase == Phase::Ride && (-0.2..2.4).contains(&since)).then(|| (f32::from(l.side), ss(-0.2, 0.2, since) * (1. - ss(1.6, 2.4, since))))
        });
        let pedalling = pose.phase == Phase::Ride && !pose.braking && pose.speed < 6.2 && dab.is_none();
        let crank = if pedalling { pose.metres / GEAR * TAU } else { (pose.metres / GEAR * TAU / FRAC_PI_2).round() * FRAC_PI_2 };
        now.insert(leg.who, Now { pose, crank, dab, size: size(&feed, bike.owner) });
    }
    if let Ok(mut slot) = NOW.lock() {
        *slot = Some(now);
    }
}

fn play(feed: &Feed) {
    let speed = feed.view.speed;
    let now = crate::tempo::seconds();
    let clock = clock(feed);
    let spills = &feed.view.bike_spills;
    let frozen = held().is_some();
    let mut first = true;
    loop {
        let mut more = false;
        let h = 1. / 60.;
        // Bodies are asked about with the runs let go of, since asking
        // where anybody is drawn looks in the runs.
        let looks: Vec<(u32, usize, Option<usize>)> = {
            let Ok(mut runs) = RUNS.lock() else { return };
            let runs = runs.get_or_insert_with(HashMap::new);
            if speed != u32::MAX && speed > 20 {
                runs.clear();
                return;
            }
            if first {
                runs.retain(|serial, _| spills.iter().any(|s| s.serial == *serial));
            }
            for s in spills.iter() {
                let age = clock - (s.at as f64 + f64::from(s.frac));
                if age < 0. {
                    runs.remove(&s.serial);
                    continue;
                }
                if !runs.contains_key(&s.serial) {
                    if age > STALE || (now == 0. && !frozen) {
                        continue;
                    }
                    let Some(mut run) = Run::new(feed, s, now) else { continue };
                    run.behind = held().unwrap_or((age * SECONDS_A_MINUTE) as f32).min(40.);
                    runs.insert(s.serial, run);
                }
            }
            runs.values().filter(|r| !r.done).map(|r| (r.serial, r.who, r.helper)).collect()
        };
        let bodies: HashMap<u32, (bool, bool)> = looks
            .iter()
            .map(|&(serial, who, helper)| {
                let stooping = crate::tumble::stooping(feed, who).is_some() || helper.is_some_and(|j| crate::tumble::stooping(feed, j).is_some());
                (serial, (stooping, crate::tumble::busy(feed, who)))
            })
            .collect();
        let mut pushes = vec![];
        let mut sends = vec![];
        let mut recalls = vec![];
        {
            let Ok(mut runs) = RUNS.lock() else { return };
            let Some(runs) = runs.as_mut() else { return };
            for run in runs.values_mut().filter(|r| !r.done) {
                let (stooping, busy) = bodies.get(&run.serial).copied().unwrap_or((false, false));
                let dt = if run.behind > 0. {
                    let step = run.behind.min(h);
                    run.behind -= step;
                    more |= run.behind > 0.;
                    step
                } else if first && !frozen && speed != u32::MAX && speed != 0 {
                    ((now - run.seen) as f32).clamp(0., 0.1)
                } else {
                    0.
                };
                run.seen = now;
                let n = (dt * 120.).ceil() as usize;
                for _ in 0..n {
                    run.step_once(feed, dt / n as f32, stooping, busy);
                }
                if let Some(dv) = run.push.take() {
                    pushes.push((run.who, dv, run.bike - dir(run.heading), run.down));
                }
                match run.stage {
                    Stage::Fetch => {
                        sends.push((run.who, run.beside()));
                        if let Some(j) = run.helper.filter(|_| run.clock > 1.2) {
                            if !run.called {
                                run.called = true;
                                pushes.push((j, Vec3::ZERO, run.bike, false));
                            }
                            sends.push((j, run.bike - (run.beside() - run.bike)));
                        }
                    }
                    Stage::Lift(_) | Stage::Back => {
                        recalls.push(run.who);
                        recalls.extend(run.helper);
                    }
                    _ => {}
                }
            }
        }
        for (who, mut dv, from, down) in pushes {
            if dv != Vec3::ZERO {
                // The island has said whether this puts them on the road;
                // the push is made hard or soft enough to agree.
                for _ in 0..14 {
                    if crate::tumble::would_fall(feed, who, dv) == down {
                        break;
                    }
                    dv *= if down { 1.25 } else { 0.8 };
                }
            }
            crate::tumble::push(feed, who, dv, from);
        }
        for (who, spot) in sends {
            crate::tumble::send(feed, who, spot);
        }
        for who in recalls {
            crate::tumble::recall(feed, who);
        }
        if !more {
            break;
        }
        if frozen {
            crate::tumble::advance(feed, h);
        }
        first = false;
    }
}

fn now_of(i: usize) -> Option<Now> {
    NOW.lock().ok()?.as_ref()?.get(&i).copied()
}

fn with_run<T>(i: usize, f: impl Fn(&Run) -> T) -> Option<T> {
    let runs = RUNS.lock().ok()?;
    runs.as_ref()?.values().find(|r| !r.done && r.who == i).map(f)
}

/// Where someone coming off a bicycle is, the way they face and whether
/// they are walking; `base_pose` asks first.
pub fn pose(_feed: &Feed, i: usize) -> Option<(Vec3, Option<f64>, bool)> {
    with_run(i, |r| (r.rider, Some(f64::from(r.face)), false))
}

/// Where a rider is, the way they face, how far onto the saddle they are
/// and whether their feet are walking.
pub(crate) fn rider(feed: &Feed, i: usize) -> Option<(Vec3, f64, f32, bool)> {
    if let Some(run) = with_run(i, |r| (r.rider, f64::from(r.face), r.seated, r.riding)) {
        return Some((run.0, run.1, if run.3 { run.2 } else { 0. }, false));
    }
    let n = now_of(i)?;
    let p = n.pose;
    let walking = matches!(p.phase, Phase::WalkOut | Phase::WalkIn | Phase::Push);
    let mut at = world(p.person);
    if p.seated > 0. {
        // The saddle is behind the cranks.
        let back = dir(p.heading as f32) * SADDLE_BACK * n.size * p.seated;
        at -= back;
    }
    Some((ground(feed, at), if walking || p.seated > 0. { p.heading } else { p.facing }, p.seated, walking))
}

/// Whether someone is on a bicycle, has one by the bars or is lately off
/// one: not somebody walking to theirs or in from it, who makes room for
/// people like anyone on foot.
pub(crate) fn about(i: usize) -> bool {
    now_of(i).is_some_and(|n| !matches!(n.pose.phase, Phase::WalkOut | Phase::WalkIn)) || with_run(i, |_| ()).is_some()
}

/// How high the saddle someone is on is.
pub(crate) fn saddle(i: usize) -> Option<f32> {
    now_of(i).map(|n| SADDLE * n.size).or_else(|| with_run(i, |_| SADDLE))
}

/// How far forward a rider's back is bent, radians.
pub(crate) fn lean(i: usize) -> Option<f32> {
    let n = now_of(i)?;
    let p = n.pose;
    (p.seated > 0.).then(|| p.seated * (0.2 + 0.25 * (-p.grade).clamp(-0.06, 0.12) / 0.12 + if p.braking { -0.08 } else { 0. }))
}

/// A rider's leg: the angle at the hip and how far the foot is drawn up.
pub(crate) fn leg(i: usize, side: f32) -> Option<(f32, f32)> {
    if let Some(seated) = with_run(i, |r| if r.riding { r.seated } else { 0. }) {
        return Some((-0.34 * seated, 0.));
    }
    let n = now_of(i)?;
    let p = n.pose;
    match p.phase {
        Phase::WalkOut | Phase::WalkIn | Phase::Push | Phase::Fallen => None,
        Phase::Mount | Phase::Dismount => {
            // The right leg goes over the saddle.
            let over = if side > 0. { 1.2 * (PI * p.seated).sin() } else { 0. };
            Some((-0.34 * p.seated - over, 0.))
        }
        Phase::Ride => {
            if let Some((foot, down)) = n.dab
                && foot * side < 0.
            {
                // The inside foot comes off the pedal and goes to the road.
                return Some((-0.34 * (1. - down) + 0.25 * down, 0.));
            }
            // The legs go round with the cranks, one a half turn behind
            // the other: forward and up over the top, back and down.
            let a = n.crank + if side > 0. { 0. } else { PI };
            Some((-0.36 - 0.2 * a.cos(), 0.1 * (0.5 + 0.5 * a.sin())))
        }
    }
}

/// A rider's arm, reaching for the bars; `None` lets it swing.
pub(crate) fn arm(i: usize, side: f32) -> Option<f32> {
    if let Some(riding) = with_run(i, |r| r.riding) {
        return riding.then_some(-0.95);
    }
    let p = now_of(i)?.pose;
    match p.phase {
        Phase::WalkOut | Phase::WalkIn | Phase::Fallen => None,
        // One hand on the bars and one on the saddle.
        Phase::Push => Some(if side > 0. { -0.8 } else { -0.35 }),
        Phase::Mount | Phase::Dismount => Some(-0.2 - 0.75 * p.seated.max(0.4)),
        Phase::Ride => Some(-0.95),
    }
}

/// A bicycle on the road, until it is stood up and ridden off.
pub(crate) fn story_subject(frame: &crate::bridge::Frame, event: &sim_core::Event, serial: u32) -> Option<usize> {
    let open = frame.bike_spills.iter()
        .any(|s| s.serial == serial && s.event == event.id && frame.minute <= s.until);
    open.then_some(event.actor)
}

/// What is going on, in a line for under the picture.
pub fn caption(feed: &Feed, i: usize) -> Option<String> {
    let first = |who: usize| feed.data.people[who].name.split_whitespace().next().unwrap_or("").to_owned();
    if let Some((stage, down, helper)) = with_run(i, |r| (r.stage, r.down, r.helper)) {
        let who = first(i);
        let floored = crate::tumble::floored(feed, i);
        return Some(match stage {
            Stage::Go if down => format!("{who} and the bicycle part company."),
            Stage::Go => format!("{who} runs out of the bicycle."),
            Stage::Fetch if floored => format!("{who} is on the road."),
            Stage::Fetch => match helper {
                Some(j) => format!("{} comes over for the bicycle.", first(j)),
                None => format!("{who} goes back for the bicycle."),
            },
            Stage::Lift(_) => "The bicycle is stood up.".to_string(),
            _ => format!("{who} rides on."),
        });
    }
    let leg = feed.view.bikes.iter().find_map(|b| b.leg.as_ref().filter(|l| l.who == i))?;
    leg.pushed.map(|why| format!("{} is {}.", first(i), why.words()))
}

fn tinted(owner: usize) -> impl Fn(On<SceneInstanceReady>, Commands, Query<&Children>, Query<&GltfMaterialName, With<Mesh3d>>, ResMut<Assets<StandardMaterial>>) {
    move |ready, mut commands, children, meshes, mut materials| {
        for child in children.iter_descendants(ready.entity) {
            if let Ok(name) = meshes.get(child)
                && name.0.ends_with("slot:paint")
            {
                let paint = StandardMaterial { base_color: crate::style::color(crate::belongings::tint(owner)), perceptual_roughness: 0.5, ..default() };
                commands.entity(child).insert(MeshMaterial3d(materials.add(paint)));
            }
        }
    }
}

fn spawn(commands: &mut Commands, server: &AssetServer, k: usize, owner: usize, scale: f32) {
    let rear = commands.spawn((SceneRoot(server.load(WHEEL)), Transform::from_translation(REAR_AXLE))).id();
    let crank = commands.spawn((SceneRoot(server.load(CRANK)), Transform::from_translation(CRANKS))).id();
    let front = commands
        .spawn((SceneRoot(server.load(WHEEL)), Transform::from_translation(Quat::from_rotation_x(RAKE) * (FRONT_AXLE - HEAD))))
        .id();
    let fork = commands
        .spawn((SceneRoot(server.load(FORK)), Transform::from_translation(HEAD).with_rotation(Quat::from_rotation_x(-RAKE))))
        .observe(tinted(owner))
        .add_child(front)
        .id();
    let frame = commands.spawn((SceneRoot(server.load(FRAME)), Transform::default())).observe(tinted(owner)).id();
    commands
        .spawn((Cycle { k, fork, front, rear, crank }, Transform::from_scale(Vec3::splat(scale)), Visibility::Hidden))
        .add_children(&[frame, fork, rear, crank]);
}

/// Where a parked bicycle stands and how it leans.
fn parked(feed: &Feed, bike: &sim_core::cycling::Bike) -> (Vec3, f32, f32, bool) {
    let d = &feed.data;
    let (at, heading) = d.bike_stand(bike.at, bike.slot);
    let room = &d.rooms[bike.at];
    let home = d.people[bike.owner].home == bike.at;
    if !room.outdoor {
        // Leant on the wall by the door: over toward the room.
        let h = heading as f32;
        let left = Vec3::new(-h.sin(), 0., h.cos());
        let to_room = (world([room.x, room.y, room.z]) - world(at)).with_y(0.);
        let side = if to_room.dot(left) > 0. { 1. } else { -1. };
        return (ground(feed, world(at)), h, -side * 0.2, bike.buckled.is_some() && home);
    }
    (ground(feed, world(at)), heading as f32, -0.14, false)
}

pub(crate) fn update(
    mut commands: Commands,
    server: Res<AssetServer>,
    feed: Res<Feed>,
    mut cycles: Query<(&Cycle, &mut Transform, &mut Visibility)>,
    mut parts: Query<&mut Transform, Without<Cycle>>,
    boards: Query<(Entity, &Board)>,
) {
    let bikes = &feed.view.bikes;
    let have = cycles.iter().count();
    for (k, bike) in bikes.iter().enumerate().skip(have) {
        spawn(&mut commands, &server, k, bike.owner, size(&feed, bike.owner));
    }
    let drawn: Vec<usize> = boards.iter().map(|(_, b)| b.0).collect();
    for (c, corner) in feed.view.bike_corners.iter().enumerate() {
        if corner.board.is_some() && !drawn.contains(&c) {
            // Off the wheels' line, facing whoever comes along it.
            let at = ground(&feed, world(corner.place) + Vec3::new(1.6, 0., 1.1));
            commands.spawn((Board(c), SceneRoot(server.load(BOARD)), Transform::from_translation(at).with_rotation(Quat::from_rotation_y(c as f32 * 1.7))));
        }
    }
    for (entity, board) in &boards {
        if feed.view.bike_corners.get(board.0).is_none_or(|c| c.board.is_none()) {
            commands.entity(entity).despawn();
        }
    }
    let runs = RUNS.lock().ok();
    let runs = runs.as_ref().and_then(|r| r.as_ref());
    for (cycle, mut tr, mut visibility) in &mut cycles {
        let Some(bike) = bikes.get(cycle.k) else {
            *visibility = Visibility::Hidden;
            continue;
        };
        *visibility = Visibility::Inherited;
        let scale = tr.scale;
        let (mut steer, mut wheel, mut crank) = (0., 0., 0.);
        let (at, heading, roll, upturned) = if let Some(run) = runs.and_then(|r| r.values().find(|r| !r.done && r.k == cycle.k)) {
            wheel = run.wheel;
            steer = run.side * 0.5 * (run.roll.abs() / 1.42);
            (run.bike, run.heading, run.roll, false)
        } else if let Some(pose) = island(&feed, cycle.k) {
            let n = now_of(bike.leg.as_ref().map_or(usize::MAX, |l| l.who));
            wheel = pose.metres / (WHEEL_R * scale.y);
            crank = n.map_or(0., |n| n.crank);
            let riding = pose.phase == Phase::Ride;
            // Into the bend by what its speed and the bend ask for.
            let lean = if riding { (pose.speed * pose.speed * pose.bend / 9.81).atan().clamp(-0.55, 0.55) } else { 0. };
            steer = if riding { (1.08 * pose.bend).atan().clamp(-0.6, 0.6) } else { 0. };
            let mut roll = -lean;
            if let Some((foot, down)) = n.and_then(|n| n.dab) {
                let t = crate::tempo::seconds() as f32;
                steer += 0.35 * down * (t * 13.).sin();
                roll += -foot * 0.16 * down;
            }
            if matches!(pose.phase, Phase::Push | Phase::WalkOut | Phase::WalkIn | Phase::Fallen) {
                // Held by the bars, or on its stand: a little off upright.
                roll = -0.08;
            }
            (ground(&feed, world(pose.bike)), pose.heading as f32, roll, false)
        } else {
            let (at, heading, roll, upturned) = parked(&feed, bike);
            (at, heading, roll, upturned)
        };
        let yaw = Quat::from_rotation_y(FRAC_PI_2 - heading);
        if upturned {
            // On its saddle and bars with the wheels in the air, being trued.
            tr.translation = at + Vec3::Y * 1.02 * scale.y;
            tr.rotation = yaw * Quat::from_rotation_z(PI);
        } else {
            // It goes over about where the tyres meet the road.
            tr.translation = at;
            tr.rotation = yaw * Quat::from_rotation_z(roll);
            // Lying down, the tyres' width keeps it off the ground.
            tr.translation.y += 0.05 * (roll.abs() / 1.42).min(1.) * scale.y;
        }
        if let Ok(mut fork) = parts.get_mut(cycle.fork) {
            fork.rotation = Quat::from_rotation_x(-RAKE) * Quat::from_rotation_y(steer);
        }
        // Rolling forward, the top of a wheel goes forward.
        for wheel_entity in [cycle.front, cycle.rear] {
            if let Ok(mut w) = parts.get_mut(wheel_entity) {
                w.rotation = Quat::from_rotation_x(wheel);
            }
        }
        if let Ok(mut c) = parts.get_mut(cycle.crank) {
            c.rotation = Quat::from_rotation_x(crank);
        }
    }
}
