//! A load that got away on a hill, as it is seen.
//!
//! The island plays a runaway a tick at a time (`sim_core::runaway::Roll`)
//! and keeps what it started from. This steps the same roll from the same
//! start at the pace of people, whatever speed the island's clock is
//! running at, so the cart goes where the island says it went and whoever
//! ran, grabbed, was sat down, stepped off the track or stood in it does
//! so in the same place on the same tick.
//!
//! Nothing here decides anything. Somebody the roll puts on the ground
//! goes down as anyone pushed over does (`tumble`), and when it is over
//! everyone walks back to where the island has them.
use crate::bridge::*;
use bevy::prelude::*;
use sim_core::runaway::{End, HZ, Happening, Kind, Launch, Load, Mode, Roll, Runaway, V, heights};
use std::collections::HashMap;
use std::sync::Mutex;

/// Real seconds one island minute lasts while stories play.
const SECONDS_A_MINUTE: f64 = 6.;
/// One older than this many island minutes is over, seen or not.
const STALE: f64 = 22.;
/// How long after it is settled before people go back to their day.
const AFTER: f32 = 1.6;
/// A cart wheel, and a drum's flange.
const WHEEL: f32 = 0.4;
const DRUM: f32 = 0.3;
/// Half the cart's track.
const AXLE: f32 = 0.58;
/// The top of the cart's bed above the ground.
const BED: f32 = 0.54;

#[derive(Clone, Copy, Debug)]
struct Actor {
    who: usize,
    at: Vec3,
    face: Vec3,
    walking: bool,
    /// When they came into it (run seconds) and where they were drawn then.
    joined: Option<(f32, Vec3)>,
    down: bool,
    released: bool,
}

struct Run {
    serial: u32,
    seen: f64,
    clock: f32,
    /// Part of a tick not yet stepped.
    owed: f32,
    roll: Roll,
    origin: Vec3,
    stone: bool,
    actors: Vec<Actor>,
    /// Pushes still to be given: who, the change of speed, and from where.
    pushes: Vec<(usize, Vec3, Vec3)>,
    after: f32,
    behind: f32,
    done: bool,
}

static RUNS: Mutex<Option<HashMap<u32, Run>>> = Mutex::new(None);
static HELD: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(u32::MAX);
/// One set up for a rehearsed still (`stage`).
static STAGED: Mutex<Option<Runaway>> = Mutex::new(None);

/// Hold every runaway at this many seconds in, for a rehearsed still.
pub(crate) fn hold(seconds: f32) {
    HELD.store(seconds.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

fn held() -> Option<f32> {
    let held = f32::from_bits(HELD.load(std::sync::atomic::Ordering::Relaxed));
    (!held.is_nan()).then_some(held)
}

fn flat(v: V) -> Vec3 {
    Vec3::new(v.x, 0., v.y)
}

fn ss(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

impl Run {
    fn new(r: &Runaway, feed: &Feed, now: f64) -> Self {
        let roll = r.roll(&feed.data);
        let [x, y, _] = r.launch.origin;
        let origin = Vec3::new(x as f32, 0., y as f32);
        let actors = std::iter::once(r.who)
            .chain(r.launch.others.iter().map(|o| o.who))
            .map(|who| Actor { who, at: origin, face: Vec3::X, walking: false, joined: None, down: false, released: false })
            .collect();
        let stone = ["basalt", "stone", "steel", "ore"].iter().any(|w| r.cargo.contains(w));
        Run { serial: r.serial, seen: now, clock: 0., owed: 0., roll, origin, stone, actors, pushes: vec![], after: 0., behind: 0., done: false }
    }

    /// A place of the roll on the ground as it is drawn.
    fn on_ground(&self, feed: &Feed, p: V) -> Vec3 {
        let q = self.origin + flat(p);
        Vec3::new(q.x, crate::roadbed::ground(feed, f64::from(q.x), f64::from(q.z)), q.z)
    }

    fn step(&mut self, feed: &Feed, dt: f32) {
        self.clock += dt;
        if self.roll.over.is_none() {
            let height = heights(&feed.ground.kernel, self.roll.launch.origin);
            self.owed += dt * HZ;
            while self.owed >= 1. && self.roll.over.is_none() {
                self.owed -= 1.;
                self.roll.step(&height);
            }
        } else {
            self.after += dt;
        }
        let settled = self.after > AFTER;
        for k in 0..self.actors.len() {
            let r = self.roll.runners[k];
            let mut a = self.actors[k];
            if a.released {
                continue;
            }
            let in_it = k == 0 || r.mode != Mode::Walking;
            if in_it && a.joined.is_none() {
                a.joined = Some((self.clock, crate::island_base(feed, a.who).0));
            }
            let Some((since, from)) = a.joined else {
                self.actors[k] = a;
                continue;
            };
            if settled {
                // Back to where the island has them, at a walk.
                let (home, heading, _) = crate::island_base(feed, a.who);
                let rate = match feed.view.speed {
                    0 | u32::MAX => 1.,
                    speed => speed.min(20) as f32,
                };
                let gap = (home - a.at).with_y(0.);
                let stride = if gap.length() > 8. { 2.6 } else { 1.5 } * rate * dt;
                if gap.length() <= stride.max(0.25) || gap.length() > 600. {
                    a.at = home;
                    if let Some(heading) = heading {
                        a.face = Vec3::new(heading.cos() as f32, 0., heading.sin() as f32);
                    }
                    a.released = true;
                } else {
                    let next = a.at + gap.normalize() * stride;
                    a.at = Vec3::new(next.x, crate::roadbed::ground(feed, f64::from(next.x), f64::from(next.z)), next.z);
                    a.face = gap.normalize();
                    a.walking = true;
                }
            } else {
                let there = self.on_ground(feed, r.at);
                // Someone walking by comes into it from where they are drawn.
                let blend = if k == 0 { 1. } else { ss((self.clock - since) / 0.6) };
                a.at = if (from - there).length() < 30. { from.lerp(there, blend) } else { there };
                a.face = flat(r.facing).normalize_or(a.face);
                a.walking = r.down <= 0. && r.vel.len() > 0.35;
                if r.down > 0. && !a.down {
                    let way = flat(if k == 0 { r.facing } else { self.roll.heading }).normalize_or(a.face);
                    self.pushes.push((a.who, way * 3.6, a.at - way));
                }
                a.down = r.down > 0.;
            }
            self.actors[k] = a;
        }
        self.done = settled && self.actors.iter().all(|a| a.released || a.joined.is_none());
    }

    fn actor(&self, who: usize) -> Option<&Actor> {
        self.actors.iter().find(|a| a.who == who && a.joined.is_some() && !a.released)
    }
}

/// Play every runaway the island has under way. Runs before anything asks
/// where anybody is.
pub fn run(feed: Res<Feed>) {
    play(&feed);
}

fn play(feed: &Feed) {
    let speed = feed.view.speed;
    let now = crate::tempo::seconds();
    let clock = feed.view.visual_time();
    let staged = STAGED.lock().ok().and_then(|s| s.clone());
    let all: Vec<&Runaway> = feed.view.runaways.iter().chain(staged.iter()).collect();
    let frozen = held().is_some();
    let mut first = true;
    loop {
        let mut pushes = vec![];
        let mut more = false;
        let h = 1. / 60.;
        {
            let Ok(mut runs) = RUNS.lock() else { return };
            let runs = runs.get_or_insert_with(HashMap::new);
            if speed != u32::MAX && speed > 20 {
                runs.clear();
                return;
            }
            if first {
                runs.retain(|serial, _| all.iter().any(|r| r.serial == *serial));
            }
            for r in all.iter() {
                let age = clock - r.at as f64;
                if age < 0. {
                    runs.remove(&r.serial);
                    continue;
                }
                if !runs.contains_key(&r.serial) {
                    if age > STALE || now == 0. && !frozen {
                        continue;
                    }
                    let mut run = Run::new(r, feed, now);
                    run.behind = held().unwrap_or((age * SECONDS_A_MINUTE) as f32).min(140.);
                    runs.insert(r.serial, run);
                }
                let run = runs.get_mut(&r.serial).unwrap();
                if run.behind > 0. {
                    let step = run.behind.min(h);
                    run.step(feed, step);
                    run.behind -= step;
                    more |= run.behind > 0.;
                    run.seen = now;
                } else if first && !run.done && !frozen && speed != u32::MAX && speed != 0 {
                    let dt = ((now - run.seen) as f32).clamp(0., 0.1);
                    run.step(feed, dt);
                    run.seen = now;
                } else {
                    run.seen = now;
                }
                pushes.append(&mut run.pushes);
            }
        }
        for (who, dv, from) in pushes {
            crate::tumble::push(feed, who, dv, from);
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

/// Where someone in a runaway is, the way they face (the island's
/// convention) and whether they are on the move; `base_pose` asks first.
pub fn pose(_feed: &Feed, i: usize) -> Option<(Vec3, Option<f64>, bool)> {
    let runs = RUNS.lock().ok()?;
    let runs = runs.as_ref()?;
    runs.values().filter(|r| !r.done).find_map(|r| {
        let a = r.actor(i)?;
        Some((a.at, Some(f64::from(a.face.z.atan2(a.face.x))), a.walking))
    })
}

/// Whether this hauler's load is out of their hands, so that the one they
/// walk with is not drawn as well.
#[allow(dead_code)] // for whoever draws the load in the hauler's hands
pub fn has_load_of(i: usize) -> bool {
    let Ok(runs) = RUNS.lock() else { return false };
    runs.as_ref().is_some_and(|runs| runs.values().any(|r| !r.done && r.actors[0].who == i))
}

fn first_name(feed: &Feed, who: usize) -> String {
    feed.data.people[who].name.split_whitespace().next().unwrap_or("").to_owned()
}

/// The line under the picture while one is being watched.
pub fn caption(feed: &Feed, i: usize) -> Option<String> {
    let runs = RUNS.lock().ok()?;
    let r = runs.as_ref()?.values().filter(|r| !r.done).find(|r| r.actor(i).is_some())?;
    let who = first_name(feed, r.actors[0].who);
    let other = |k: usize| first_name(feed, r.actors[k].who);
    let f = &r.roll;
    let it = if f.launch.kind == Kind::Cart { "cart" } else { "drum" };
    let lately = f.seen.iter().rev().find(|&&(tick, _)| (f.tick - tick) as f32 / HZ < 2.8).map(|&(_, h)| h);
    Some(match (f.state, lately) {
        (Load::Held, _) => format!("{who} has a loaded {it} on a hill."),
        (Load::Loose, Some(Happening::Lunge(_))) => format!("{who} grabs, and it is not there."),
        (Load::Loose, Some(Happening::Dragged(_))) => format!("{who} had it. Now the road has {who}."),
        (Load::Loose, Some(Happening::Dodged(k))) => format!("{} steps off the track.", other(k)),
        (Load::Loose, Some(Happening::Clipped(k))) => format!("It catches {} going by.", other(k)),
        (Load::Loose, Some(Happening::Bowled(k))) => format!("It finds {}.", other(k)),
        (Load::Loose, Some(Happening::OffRoad)) => format!("The track bends. The {it} does not."),
        (Load::Loose, _) if f.over.is_some() => format!("{who} lets it go."),
        (Load::Loose, _) => format!("{who} is after a {it}. The {it} is winning."),
        (Load::Rest, _) => format!("It has run out of hill. {who} is on the way."),
        (Load::Tipped, _) => format!("The {it} is on its side in the heather."),
        (Load::Wall(room), _) => format!("It has knocked at {}.", feed.data.rooms[room].spoken()),
        (Load::Sea, _) => "It is in the water.".to_string(),
        (Load::Caught(0), _) => format!("{who} has it."),
        (Load::Caught(k), _) => format!("{} has it for {who}.", other(k)),
    })
}

/// The runaway under way nearest `aim`: who has lost it, where they are
/// and where the load is now.
pub fn nearest(feed: &Feed, aim: Vec3) -> Option<(usize, Vec3, Vec3)> {
    let runs = RUNS.lock().ok()?;
    runs.as_ref()?
        .values()
        .min_by(|a, b| a.origin.distance_squared(aim).total_cmp(&b.origin.distance_squared(aim)))
        .map(|r| (r.actors[0].who, r.actors[0].at, r.on_ground(feed, r.roll.at)))
}

/// The frame that keeps the cause and the consequence both in it: the
/// middle between whoever lost it and the load, and how wide to stand.
pub fn framing(feed: &Feed, i: usize) -> Option<(Vec3, f32)> {
    let runs = RUNS.lock().ok()?;
    let r = runs.as_ref()?.values().filter(|r| !r.done && r.after <= AFTER).find(|r| r.actor(i).is_some())?;
    let owner = r.actors[0].at;
    let load = r.on_ground(feed, r.roll.at);
    // Lead it a little: what it is about to meet matters more than where
    // it has been.
    let ahead = load + flat(r.roll.vel) * 1.2;
    let apart = owner.distance(ahead);
    Some((owner.lerp(ahead, 0.62) + Vec3::Y, (apart * 1.35 + 20.).clamp(30., 170.)))
}

/// A line for the rehearsal's log: where each run has got to.
pub fn report() -> String {
    let Ok(runs) = RUNS.lock() else { return String::new() };
    let Some(runs) = runs.as_ref() else { return "no runaway is being played".into() };
    runs.values()
        .map(|r| {
            let f = &r.roll;
            format!(
                "runaway {} at {:.1}s: {:?} at ({:.1}, {:.1}) going {:.1} m/s, on road {}, owner {:?} at ({:.1}, {:.1}); seen {:?}",
                r.serial,
                r.clock,
                f.state,
                f.at.x,
                f.at.y,
                f.vel.len(),
                f.on_road,
                f.runners[0].mode,
                f.runners[0].at.x,
                f.runners[0].at.y,
                f.seen
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// Set one up on the made way nearest `aim`, for a rehearsed still: the
/// resident nearest it is given a loaded cart at the steepest place within
/// reach, and the next two are walking up to meet it. A development rig;
/// the island knows nothing of it.
pub(crate) fn stage(feed: &Feed, aim: Vec3) {
    let Ok(mut staged) = STAGED.lock() else { return };
    if staged.is_some() {
        return;
    }
    let d = &feed.data;
    let height = |x: f32, z: f32| feed.ground.kernel.height(f64::from(x), f64::from(z)) as f32;
    // The stretch that passes nearest the aim, and its steepest place.
    let mut best: Option<(f32, (usize, usize), Vec2, Vec2)> = None;
    for (j, room) in d.rooms.iter().enumerate() {
        if room.parent == j {
            continue;
        }
        let points = d.leg(j, room.parent).points();
        for w in points.windows(2) {
            let (a, b) = (Vec2::new(w[0][0] as f32, w[0][1] as f32), Vec2::new(w[1][0] as f32, w[1][1] as f32));
            let len = (b - a).length();
            if len < 1. || a.distance(aim.xz()) > 260. {
                continue;
            }
            let along = (b - a) / len;
            let steps = (len / 4.).ceil() as usize;
            for s in 0..=steps {
                let p = a + (b - a) * (s as f32 / steps as f32);
                if p.distance(aim.xz()) > 220. {
                    continue;
                }
                let (lo, hi) = (p - along * 3., p + along * 3.);
                let grade = (height(hi.x, hi.y) - height(lo.x, lo.y)) / 6.;
                if best.as_ref().is_none_or(|b| grade.abs() > b.0.abs()) {
                    best = Some((grade, (j, room.parent), p, along));
                }
            }
        }
    }
    let Some((grade, leg, p, along)) = best else { return };
    let going = if grade > 0. { -along } else { along };
    let mut near: Vec<usize> = (0..d.people.len()).filter(|&i| d.people[i].age >= 16 && d.people[i].machine.is_none()).collect();
    near.sort_by(|&x, &y| {
        let far = |i: usize| crate::island_base(feed, i).0.xz().distance(aim.xz());
        far(x).total_cmp(&far(y))
    });
    let Some(&who) = near.first() else { return };
    let build = |i: usize| sim_core::gust::Build::of(&d.people[i]);
    let others = near
        .iter()
        .skip(1)
        .take(2)
        .enumerate()
        .map(|(k, &j)| sim_core::gust::Other {
            who: j,
            at: V::new(going.x, going.y) * (26. + 22. * k as f32) + V::new(-going.y, going.x) * (0.3 - 0.5 * k as f32),
            going: V::new(-going.x, -going.y),
            keen: k == 1,
            build: build(j),
        })
        .collect();
    let launch = Launch {
        origin: [f64::from(p.x), f64::from(p.y), f64::from(height(p.x, p.y))],
        going: V::new(going.x, going.y),
        leg: sim_core::runaway::Stretch { from: leg.0, to: leg.1, crossing: None },
        kind: Kind::Cart,
        kg: 168.,
        grip: 0.42,
        seed: 11,
        owner: build(who),
        sea: sim_core::geography::ground::SEA_LEVEL as f32,
        others,
    };
    println!("rehearsal: a cart staged at x {:.1} z {:.1} on a grade of {:.2}, with {}", p.x, p.y, grade, d.people[who].name);
    *staged = Some(Runaway {
        serial: u32::MAX - 7,
        who,
        thing: None,
        word: "hand cart".into(),
        cargo: "basalt".into(),
        room: leg.1,
        at: feed.view.minute,
        until: feed.view.minute + 20,
        launch,
        end: End::Left,
        ticks: 0,
        went: 0.,
        top: 0.,
        ran: 0.,
        lunges: 0,
        dragged: false,
        off_road: false,
        met: vec![],
        rest: [0., 0.],
        event: 0,
        closed: None,
    });
}

/// A load that is out of its hauler's hands, by the runaway's serial.
#[derive(Component)]
pub struct Loose(u32);
/// A cart wheel: -1 the left, 1 the right.
#[derive(Component)]
pub struct Wheel;
/// What is on the cart.
#[derive(Component)]
pub struct Cargo;
/// The drum itself, which turns.
#[derive(Component)]
pub struct Spool;

/// Where the load stands and how.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Lie {
    kind: Kind,
    stone: bool,
    /// The ground under its axle.
    at: Vec3,
    /// The way its wheels point, level.
    heading: Vec3,
    /// How far the ground falls ahead of it, radians, nose down positive.
    pitch: f32,
    /// How far over on its side it is.
    over: f32,
    spin: f32,
    /// Shaking on the track.
    shake: f32,
}

impl Lie {
    fn root(self) -> Transform {
        let heading = self.heading.normalize_or(Vec3::Z);
        let yaw = Quat::from_rotation_arc(Vec3::Z, heading);
        match self.kind {
            Kind::Cart => Transform {
                translation: self.at + Vec3::Y * (0.32 * self.over.sin().abs() + self.shake),
                rotation: yaw * Quat::from_rotation_x(self.pitch) * Quat::from_rotation_z(self.over),
                scale: Vec3::ONE,
            },
            Kind::Drum => Transform { translation: self.at + Vec3::Y * (DRUM + self.shake), rotation: yaw * Quat::from_rotation_z(self.over), scale: Vec3::ONE },
        }
    }
}

fn live(feed: &Feed, r: &Run) -> Lie {
    let f = &r.roll;
    let at = r.on_ground(feed, f.at);
    let heading = flat(f.heading).normalize_or(Vec3::Z);
    let (fore, aft) = (r.on_ground(feed, f.at + f.heading * 0.6), r.on_ground(feed, f.at + f.heading * -0.6));
    let pitch = ((aft.y - fore.y) / 1.2).atan();
    let speed = f.vel.len();
    let rough = if f.on_road { 0.012 } else { 0.035 };
    let shake = if f.state == Load::Loose { rough * (speed / 4.).min(1.5) * (f.seconds() * 23.).sin().abs() } else { 0. };
    let mut lie = Lie { kind: f.launch.kind, stone: r.stone, at, heading, pitch, over: 0., spin: f.rolled / if f.launch.kind == Kind::Cart { WHEEL } else { DRUM }, shake };
    match f.state {
        Load::Tipped => lie.over = 1.42,
        Load::Sea => {
            lie.at.y = f.launch.sea - 0.3;
            lie.over = 0.35;
        }
        Load::Rest | Load::Wall(_) if f.launch.kind == Kind::Drum => lie.over = 1.5,
        // Set down, a cart stands on its legs.
        Load::Held => lie.pitch -= 0.06,
        _ => {}
    }
    lie
}

type Looks = (Handle<Scene>, Handle<Scene>, Handle<Scene>, Handle<Scene>, Handle<Scene>);

/// Draw each load that is out of its hauler's hands.
pub fn show(
    mut commands: Commands,
    feed: Res<Feed>,
    server: Res<AssetServer>,
    mut loose: Query<(Entity, &Loose, &mut Transform), (Without<Wheel>, Without<Cargo>, Without<Spool>)>,
    mut wheels: Query<(&ChildOf, &mut Transform), (With<Wheel>, Without<Loose>, Without<Cargo>, Without<Spool>)>,
    mut cargo: Query<(&ChildOf, &mut Transform), (With<Cargo>, Without<Loose>, Without<Wheel>, Without<Spool>)>,
    mut spools: Query<(&ChildOf, &mut Transform), (With<Spool>, Without<Loose>, Without<Wheel>, Without<Cargo>)>,
    mut looks: Local<Option<Looks>>,
) {
    let mut lies: HashMap<u32, Lie> = HashMap::new();
    if (feed.view.speed == u32::MAX || feed.view.speed <= 20)
        && let Ok(runs) = RUNS.lock()
    {
        for r in runs.iter().flat_map(|runs| runs.values()).filter(|r| !r.done) {
            // Once people are walking away it is in their hands again.
            if r.after <= AFTER + 0.6 {
                lies.insert(r.serial, live(&feed, r));
            }
        }
    }
    let mut drawn: HashMap<Entity, Lie> = HashMap::new();
    for (entity, Loose(serial), mut place) in &mut loose {
        let Some(lie) = lies.remove(serial) else {
            commands.entity(entity).despawn();
            continue;
        };
        place.set_if_neq(lie.root());
        drawn.insert(entity, lie);
    }
    for (parent, mut place) in &mut wheels {
        if let Some(lie) = drawn.get(&parent.parent()) {
            place.rotation = Quat::from_rotation_x(lie.spin);
        }
    }
    for (parent, mut place) in &mut spools {
        if let Some(lie) = drawn.get(&parent.parent()) {
            place.rotation = Quat::from_rotation_x(lie.spin);
        }
    }
    for (parent, mut place) in &mut cargo {
        if let Some(lie) = drawn.get(&parent.parent()) {
            // On its side, what was on it is on the ground beside it.
            place.set_if_neq(if lie.over > 1. {
                let root = lie.root();
                let side = Quat::from_rotation_arc(Vec3::Z, lie.heading.normalize_or(Vec3::Z)) * Vec3::X;
                let heap = Transform::from_translation(lie.at - side * 1.05).with_scale(Vec3::new(1.5, 0.55, 1.1));
                Transform::from_matrix(root.to_matrix().inverse() * heap.to_matrix())
            } else {
                Transform::from_xyz(0., BED, 0.)
            });
        }
    }
    let (cart, wheel, stone, bundle, drum) = looks.get_or_insert_with(|| {
        let load = |name: &str| server.load(format!("models/tango/tools/{name}.glb#Scene0"));
        (load("hand_cart"), load("cart_wheel"), load("cart_load_stone"), load("cart_load_bundle"), load("cable_drum"))
    });
    for (serial, lie) in lies {
        match lie.kind {
            Kind::Cart => {
                commands.spawn((
                    Loose(serial),
                    lie.root(),
                    Visibility::Visible,
                    children![
                        (SceneRoot(cart.clone()), Transform::IDENTITY),
                        (Wheel, SceneRoot(wheel.clone()), Transform::from_xyz(-AXLE, WHEEL, 0.)),
                        (Wheel, SceneRoot(wheel.clone()), Transform::from_xyz(AXLE, WHEEL, 0.)),
                        (Cargo, SceneRoot(if lie.stone { stone.clone() } else { bundle.clone() }), Transform::from_xyz(0., BED, 0.)),
                    ],
                ));
            }
            Kind::Drum => {
                commands.spawn((Loose(serial), lie.root(), Visibility::Visible, children![(Spool, SceneRoot(drum.clone()), Transform::IDENTITY)]));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cart_stands_on_its_wheels_and_lies_on_its_side() {
        let lie = Lie { kind: Kind::Cart, stone: true, at: Vec3::new(3., 1., 2.), heading: Vec3::X, pitch: 0., over: 0., spin: 0., shake: 0. };
        let t = lie.root();
        // The axle is over the ground it stands on, and its nose is the way
        // it is going.
        assert!((t.transform_point(Vec3::new(0., WHEEL, 0.)) - Vec3::new(3., 1. + WHEEL, 2.)).length() < 1e-4);
        assert!((t.transform_point(Vec3::Z) - Vec3::new(4., 1., 2.)).length() < 1e-4);
        // On its side nothing of the bed is under the ground.
        let over = Lie { over: 1.42, ..lie }.root();
        let lowest = [(-AXLE, 0.), (AXLE, 0.), (-AXLE, BED + 0.4), (AXLE, BED + 0.4)]
            .into_iter()
            .map(|(x, y)| over.transform_point(Vec3::new(x, y, 0.)).y)
            .fold(f32::MAX, f32::min);
        assert!(lowest > 1. - 0.3, "{lowest}");
    }
}
