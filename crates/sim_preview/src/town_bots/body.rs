//! A town bot as a body in the street. The island says where each bot
//! ought to be on its way (`sim_core::town_bot_pose`); this is the box on
//! four wheels that drives after that point and is in the way of whatever
//! else is in the street.
//!
//! It has a weight and a velocity. Its wheels pull it toward its place on
//! the route, and everything else is contact: it noses into the shins of
//! whoever does not see it coming and shares the blow with them by weight
//! (what their body does with it is `crate::tumble`), it is shouldered
//! aside by walkers, bounced off parked vehicles, thrown by moving ones
//! and by the driver's own bot, and it stops at a wall. Hit hard enough it
//! goes over on its side, and then the island is told, so that it lies
//! there until somebody really comes and sets it on its wheels.
//!
//! Far from where anyone is looking, or with time running fast, a bot is
//! simply where the island has it.
use super::*;
use crate::scene::Footprint;
use sim_core::Struck;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

/// The bumper, as a circle on the ground, and half its width over the wheels.
pub const RADIUS: f32 = 0.5;
const HALF: f32 = 0.47;
/// Kilograms, with its cells and an empty tray.
pub const MASS: f32 = 38.;
const SHINS: f32 = 0.28;
const ICON: f32 = 0.75;
/// Closing slower than this it leans on someone; faster, it is a bump.
const PRESS: f32 = 0.35;
/// A change of speed at least this great puts it on its side.
const UPSET: f32 = 1.7;
/// How hard the wheels pull toward its place on the route, per second,
/// and the most they can change its speed by in a second.
const PULL: f32 = 3.;
const GRIP: f32 = 4.;
/// Its own pace, and how fast it may go to catch its place up.
const PACE: f32 = 1.3;
const CATCH_UP: f32 = 2.6;
/// It stands this long after running into someone, as if thinking.
const SORRY: f32 = 1.4;
/// Further than this from its place, it is simply put there.
const ADRIFT: f32 = 14.;
/// Bodies are only worked out this near to where the camera looks.
const WATCHED: f32 = 260.;
/// How bounced a knock comes back.
const BOUNCE: f32 = 1.25;
/// Seconds before the same person is bumped by the same bot again.
const AGAIN: f32 = 4.;
/// How soon it would arrive and how near it would pass, for someone who
/// sees it coming to step out of its way.
const NOTICE: std::ops::Range<f32> = 0.2..0.9;
const BERTH: f32 = 0.7;

#[derive(Clone, Copy, Default, Debug)]
pub struct Phys {
    pub live: bool,
    pub at: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    /// A lean it has from what it is stuck in.
    lean: f32,
    pub odometer: f32,
    pub vel: Vec3,
    /// Turning it did not ask for, radians a second.
    spin: f32,
    /// Pitch and roll on its springs after a knock.
    rock: Vec2,
    rock_v: Vec2,
    /// How far over on its side it is, and which side it goes down on.
    pub tip: f32,
    tip_v: f32,
    side: f32,
    hold: f32,
    asked: f32,
    /// How far the wheels have worked out of the snag under pressure.
    pub(super) purchase: f32,
    contact: f32,
    freed: f32,
    shunts: u32,
    place: Vec3,
    /// Wheel turns owed to whoever draws it.
    pub turned: f32,
    #[cfg(test)]
    pub bumps: u32,
}

impl Phys {
    pub(super) fn just_freed(&self) -> bool {
        self.freed > 0.
    }

    pub fn over(&self) -> bool {
        self.tip.abs() > 1.2
    }

    /// The whole turn of the box: heading, the ground's slope and its
    /// springs, and lying on its side.
    pub fn rotation(&self) -> Quat {
        let roll = self.lean;
        Quat::from_rotation_y(self.yaw)
            * Quat::from_rotation_x(self.pitch + self.rock.x)
            * Quat::from_rotation_z(roll * (1. - self.tip.abs() / FRAC_PI_2) + self.rock.y + self.tip)
    }

    /// Where the box is drawn: going over, it turns about the wheels it
    /// goes over on, not about its middle.
    pub fn origin(&self) -> Vec3 {
        let pivot = Vec3::new(-self.tip.signum() * HALF, 0., 0.);
        let lifted = pivot - Quat::from_rotation_z(self.tip) * pivot;
        self.at + Quat::from_rotation_y(self.yaw) * lifted
    }

    fn knocked(&mut self, dv: Vec3) {
        let local = Quat::from_rotation_y(-self.yaw) * dv;
        self.rock_v += Vec2::new(-local.z, -local.x) * 1.4;
        if self.tip == 0. && local.x.abs() > 0.2 {
            self.side = -local.x.signum();
        }
    }

    // The axle stays at the pivot as it falls. The bumper needs to meet
    // the box out beyond that pivot, especially on the lid side.
    pub(super) fn centre(&self) -> Vec3 {
        let up = Quat::from_rotation_y(self.yaw) * Quat::from_rotation_z(self.tip) * Vec3::Y;
        self.origin() + up.with_y(0.) * 0.35
    }

    /// Direction of useful force. A fallen box rolls back over the wheel
    /// touching the ground. An upright one needs a push along its track.
    pub(super) fn push_way(&self, cause: Snagged) -> Vec3 {
        let local = if cause == Snagged::Tipped {
            Vec3::X * self.side
        } else {
            Vec3::NEG_Z
        };
        Quat::from_rotation_y(self.yaw) * local
    }

    /// Use the impulse the bumper actually gave up. A fast blow spends
    /// much of it bouncing off. A steady drive keeps adding to it.
    fn press(&mut self, cause: Snagged, normal: Vec3, impulse: f32) -> bool {
        let alignment = -self.push_way(cause).dot(normal);
        if alignment < 0.48 || (cause == Snagged::Tipped && self.tip.abs() < 0.5) {
            return false;
        }
        let resistance = match cause {
            Snagged::Lost => 20.,
            Snagged::Step => 64.,
            Snagged::Rut => 90.,
            Snagged::Mud | Snagged::Slope => 122.,
            Snagged::Tipped => 145.,
        };
        self.contact = 0.23;
        self.purchase = (self.purchase + impulse.min(42.) * alignment / resistance).min(1.);
        self.purchase >= 1.
    }

    /// The box on its springs, and going over or being set up again.
    fn settle(&mut self, tipped: bool, dt: f32) {
        let steps = (dt * 200.).ceil().max(1.) as u32;
        let h = dt / steps as f32;
        for _ in 0..steps {
            self.rock_v -= (self.rock * 120. + self.rock_v * 9.) * h;
            self.rock = (self.rock + self.rock_v * h).clamp_length_max(0.3);
        }
        if self.side == 0. {
            self.side = 1.;
        }
        self.contact = (self.contact - dt).max(0.);
        if self.contact == 0. {
            self.purchase = (self.purchase - dt * 0.72).max(0.);
        }
        if tipped && self.purchase > 0. {
            // Rock about the grounded edge. Back off before the centre
            // of mass passes over it and the box falls back onto its lid side.
            let target = self.side * (FRAC_PI_2 - 0.93 * self.purchase);
            self.tip += (target - self.tip).clamp(-dt * 2., dt * 2.);
            self.tip_v = 0.;
        } else if tipped {
            if self.tip.abs() < FRAC_PI_2 {
                // Past its wheels it only goes faster, until the ground.
                self.tip_v += self.side * 14. * (0.3 + self.tip.abs().sin()) * dt;
                self.tip += self.tip_v * dt;
                if self.tip.abs() >= FRAC_PI_2 {
                    self.tip = self.side * FRAC_PI_2;
                    self.rock_v.y -= self.tip_v * 0.25;
                    self.tip_v = 0.;
                }
            }
        } else if self.tip != 0. {
            // Somebody has it by the handle.
            let back = (1.5 * dt).min(self.tip.abs());
            self.tip -= self.tip.signum() * back;
            self.tip_v = 0.;
            if self.tip.abs() < 1e-3 {
                self.tip = 0.;
                self.rock_v.y += self.side * 1.2;
            }
        }
    }
}

#[derive(Default)]
pub struct Store {
    pub bots: [Phys; BODIES],
    recent: Vec<(usize, usize, f32)>,
    cars: Vec<Vec3>,
    people: Vec<(usize, Vec3)>,
    walls: Option<Arc<Vec<Footprint>>>,
}

pub type Bodies = std::sync::Mutex<Store>;

/// Where one of the bots is drawn, if it is.
pub fn seen(feed: &Feed, k: usize) -> Option<Phys> {
    feed.bots.lock().ok().and_then(|s| s.bots.get(k).copied()).filter(|p| p.live)
}

fn turn(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

/// Whether the island has this bot lying on its side, not yet in hand.
fn tipped(feed: &Feed, bot: &TownBot) -> bool {
    let now = feed.view.visual_time();
    let pose = town_bot_pose(&feed.data, bot, now);
    pose.stuck == Some(Snagged::Tipped)
        && !pose.helper.is_some_and(|(_, since)| (now - since as f64) / PUSH as f64 > f64::from(AT_IT) + 0.1)
}

/// How many island seconds go by in one of the watcher's.
fn rate(feed: &Feed) -> Option<f32> {
    match feed.view.speed {
        u32::MAX => None,
        s => Some(s as f32),
    }
}

/// One frame for every bot. `eyes` are the cameras and what they look at.
pub fn step(feed: &Feed, eyes: &[Vec3], dt: f32, seconds: f32) {
    step_at(feed, eyes, dt, seconds, rate(feed).unwrap_or(0.));
}

fn step_at(feed: &Feed, eyes: &[Vec3], dt: f32, seconds: f32, rate: f32) {
    let Ok(mut guard) = feed.bots.lock() else { return };
    let store = &mut *guard;
    // Stopped: everything holds where it is. Zero is the same, and puts
    // anything not yet drawn where the island has it.
    let dt = dt.min(0.1);
    let bots = &feed.view.town_bots;
    store.recent.retain_mut(|r| {
        r.2 -= dt;
        r.2 > 0.
    });
    let mut places = [None; BODIES];
    let mut bodied = false;
    for k in 0..BODIES {
        let p = &mut store.bots[k];
        let Some(bot) = bots.get(k) else {
            p.live = false;
            continue;
        };
        let (place, yaw, pitch, roll, spin) = stance(feed, k, bot, p.odometer, seconds);
        p.turned = 0.;
        let down = tipped(feed, bot);
        let adrift = !p.live || p.at.distance(place) > ADRIFT;
        if rate == 0. && !adrift {
            continue;
        }
        let watched = eyes.iter().any(|e| place.distance(*e) < WATCHED) && (1. ..=20.).contains(&rate);
        if adrift || !watched {
            // Simply where the island has it.
            let odometer = p.odometer;
            let side = if p.side == 0. { 1. } else { p.side };
            let was = *p;
            *p = Phys { live: true, at: place, yaw, odometer, place, side, lean: roll, ..default() };
            if !adrift {
                let ease = 1. - (-dt * 7.).exp();
                p.at = was.at.lerp(place, ease);
                p.yaw = was.yaw + turn(was.yaw, yaw) * ease;
                p.pitch = was.pitch;
                let moved = (p.at - was.at).with_y(0.).length();
                p.odometer += moved;
                p.turned = moved / 0.19;
            }
            p.tip = if down { side * FRAC_PI_2 } else { 0. };
        } else {
            p.freed = (p.freed - dt).max(0.);
            if bot.shunts > p.shunts {
                p.freed = 3.;
                p.purchase = 0.;
            }
            bodied = true;
        }
        p.shunts = bot.shunts;
        p.turned += spin * dt;
        places[k] = Some((place, yaw, pitch, roll, down, !adrift && watched));
    }
    // Who and what is in the street, once for all of them.
    let (boxes, cars, people) = if bodied {
        let boxes = crate::rover::cars(feed);
        let island = dt * rate;
        let last = std::mem::take(&mut store.cars);
        let cars: Vec<Vec3> = boxes
            .iter()
            .enumerate()
            .map(|(i, f)| {
                last.get(i)
                    .filter(|_| last.len() == boxes.len() && island > 0.)
                    .map_or(Vec3::ZERO, |&was| ((f.centre - was) / island).with_y(0.).clamp_length_max(15.))
            })
            .collect();
        store.cars = boxes.iter().map(|f| f.centre).collect();
        let was = std::mem::take(&mut store.people);
        let mut people = Vec::new();
        for i in 0..feed.data.people.len() {
            let (person, pose) = (&feed.data.people[i], &feed.view.poses[i]);
            if !person.is_active()
                || person.born_at.is_some()
                || pose.voyage.is_some()
                || pose.act == sim_core::Act::Sleep
                || crate::freight::riding(feed, i)
                || crate::services::riding(feed, i)
            {
                continue;
            }
            let at = crate::location(feed, i);
            if !places.iter().flatten().any(|p| p.5 && p.0.distance_squared(at) < 64.) {
                continue;
            }
            let walk = was
                .iter()
                .find(|w| w.0 == i)
                .filter(|_| island > 0.)
                .map_or(Vec3::ZERO, |w| ((at - w.1) / island).with_y(0.).clamp_length_max(2.5));
            people.push((i, at, walk));
        }
        store.people = people.iter().map(|p| (p.0, p.1)).collect();
        (boxes, cars, people)
    } else {
        store.cars.clear();
        store.people.clear();
        (vec![], vec![], vec![])
    };
    let walls = if bodied {
        Some(store.walls.get_or_insert_with(|| Arc::new(crate::scene::ground_footprints(&feed.data))).clone())
    } else {
        None
    };
    let street = Street { boxes, cars, people, walls, sees: None };
    for k in 0..BODIES {
        let Some((place, yaw, pitch, lean, down, true)) = places[k] else { continue };
        let mut p = store.bots[k];
        p.lean = lean * (1. - p.purchase);
        let pitch = if down { pitch } else { pitch + 0.14 * p.purchase };
        let belled = bots[k].trims.iter().any(|t| t.kind == sim_core::Trim::Bell);
        let goal = Goal { place, yaw, pitch, down, belled };
        p.drive(feed, k, &goal, &street, &mut store.recent, dt, dt * rate);
        store.bots[k] = p;
    }
}

/// Whatever a bot can run into this frame.
struct Street {
    boxes: Vec<Footprint>,
    /// How fast each box is moving.
    cars: Vec<Vec3>,
    /// Who is near, where, and how they are walking.
    people: Vec<(usize, Vec3, Vec3)>,
    walls: Option<Arc<Vec<Footprint>>>,
    /// Whether people see it coming, when a test must know.
    sees: Option<bool>,
}

/// Where a bot means to be and how it means to stand.
struct Goal {
    place: Vec3,
    yaw: f32,
    pitch: f32,
    /// The island has it on its side.
    down: bool,
    belled: bool,
}

impl Phys {
    /// One frame of one bot as a body: `dt` of the watcher's time and
    /// `whole` of the island's.
    fn drive(
        &mut self,
        feed: &Feed,
        k: usize,
        goal: &Goal,
        street: &Street,
        recent: &mut Vec<(usize, usize, f32)>,
        dt: f32,
        whole: f32,
    ) {
        let p = self;
        let (place, down) = (goal.place, goal.down);
        let from = p.at;
        // Island time in small pieces, so a fast clock is not a long leap.
        let pieces = (whole / 0.04).ceil().max(1.) as u32;
        let h = whole / pieces as f32;
        let pace = ((place - p.place).with_y(0.).length() / whole.max(1e-4)).clamp(PACE, CATCH_UP);
        for _ in 0..pieces {
            p.hold = (p.hold - h).max(0.);
            p.asked = (p.asked - h).max(0.);
            let gap = (place - p.at).with_y(0.);
            let lying = down || p.tip != 0.;
            if lying {
                // On its side it slides to a stop.
                p.vel *= (-3.5 * h).exp();
                p.spin *= (-2. * h).exp();
            } else {
                let mut want = if p.hold > 0. { Vec3::ZERO } else { (gap * PULL).clamp_length_max(pace) };
                // It has no eyes, but whoever it has just touched it knows
                // is there, and it feels its way round them.
                for &(i, at, _) in &street.people {
                    let apart = (p.at - at).with_y(0.);
                    if apart.length() > RADIUS + SHINS + 0.45 || !recent.iter().any(|r| r.0 == k && r.1 == i) {
                        continue;
                    }
                    let n = apart.normalize_or_zero();
                    let into = -want.dot(n);
                    if into > 0. {
                        let round = Vec3::Y.cross(n) * if k % 2 == 0 { 1. } else { -1. };
                        want += n * into + round * into;
                    }
                }
                p.vel += (want - p.vel).clamp_length_max(GRIP * h);
                p.yaw += turn(p.yaw, goal.yaw) * (1. - (-h * 6.).exp());
                p.spin *= (-4. * h).exp();
            }
            p.yaw += p.spin * h;
            for &(i, at, walk) in &street.people {
                if (at.y - p.at.y).abs() > 1. {
                    continue;
                }
                let apart = (p.at - at).with_y(0.);
                let icon = feed.data.people[i].machine.is_some();
                let reach = RADIUS + if icon { ICON } else { SHINS };
                let dist = apart.length();
                let rel = p.vel - walk;
                let fresh = !recent.iter().any(|r| r.0 == k && r.1 == i);
                if dist >= reach {
                    if !icon && fresh {
                        warn(feed, k, i, at, walk, p.at, rel, goal.belled, street.sees);
                    }
                    continue;
                }
                let n = if dist > 1e-3 { apart / dist } else { Quat::from_rotation_y(p.yaw) * Vec3::Z };
                let closing = -rel.dot(n);
                if icon || crate::tumble::floored(feed, i) {
                    // An Icon does not move, and nobody is driven over.
                    p.vel += n * closing.max(0.);
                } else if closing > PRESS && -p.vel.dot(n) > PRESS && !lying {
                    // Two bodies share the blow by their weights.
                    let theirs = crate::tumble::mass(feed, i);
                    let dv = -n * BOUNCE * closing * MASS / (MASS + theirs);
                    let hard = crate::tumble::would_fall(feed, i, dv);
                    crate::tumble::push(feed, i, dv, p.at + Vec3::Y * 0.4);
                    let back = n * BOUNCE * closing * theirs / (MASS + theirs);
                    p.vel += back;
                    p.knocked(back);
                    p.hold = SORRY;
                    if fresh {
                        recent.push((k, i, AGAIN));
                        let _ = feed.input.try_send(Cmd::TownBotBump(k, i, hard));
                        #[cfg(test)]
                        {
                            p.bumps += 1;
                        }
                    }
                } else {
                    // Leaning on them, or in their way: they do not give,
                    // and somebody walking moves the box aside.
                    p.vel += n * closing.max(0.);
                }
                // Out of them, and a little round them, so that it does not
                // sit nose to shin for ever.
                let round = Vec3::Y.cross(n) * if k % 2 == 0 { 1. } else { -1. };
                p.at += n * (reach - dist) + round * 0.5 * h;
            }
            for (f, &car) in street.boxes.iter().zip(&street.cars) {
                if f.centre.distance_squared(p.at) > 100. || (f.centre.y - p.at.y).abs() > 2. {
                    continue;
                }
                let Some((n, depth)) = crate::rover::into(f, p.at, RADIUS) else { continue };
                let rel = p.vel - car;
                let closing = -rel.dot(n);
                if closing > 0. {
                    let thrown = n * closing * if closing > 1.5 { 1.3 } else { 1. };
                    p.vel = rel + thrown + car;
                    p.spin += (Quat::from_rotation_y(p.yaw) * Vec3::NEG_Z).cross(n).y * closing * 0.6;
                    p.knocked(thrown);
                    if closing > UPSET && car.length() > 1. && p.asked == 0. {
                        p.asked = 3.;
                        let _ = feed.input.try_send(Cmd::TownBotUpset(k, Struck::Vehicle));
                    }
                }
                p.at += n * depth;
            }
            // Walls, unless its own way goes through one.
            if let Some(walls) = &street.walls
                && gap.length() < 3.
            {
                for f in walls.iter() {
                    if f.centre.distance_squared(p.at) > 900. || crate::rover::into(f, place, RADIUS).is_some() {
                        continue;
                    }
                    let Some((n, depth)) = crate::rover::into(f, p.at, RADIUS * 0.8) else { continue };
                    let into = -p.vel.dot(n);
                    if into > 0. {
                        p.vel += n * into * if into > 1.5 { 1.25 } else { 1. };
                        if into > 1.5 {
                            p.knocked(n * into);
                        }
                    }
                    p.at += n * depth;
                }
            }
            p.at += p.vel.with_y(0.) * h;
        }
        p.at = ground(feed, p.at);
        p.place = place;
        let moved = (p.at - from).with_y(0.);
        p.odometer += moved.length();
        // Wheels turn with the ground going by under them, or idly in the air.
        let along = moved.dot(Quat::from_rotation_y(p.yaw) * Vec3::NEG_Z);
        p.turned += if p.over() { 5. * dt } else { along / 0.19 };
        // Lie along the ground it stands on.
        let nose = Quat::from_rotation_y(p.yaw) * Vec3::NEG_Z * 0.4;
        let fall = ground(feed, p.at + nose).y - ground(feed, p.at - nose).y;
        let slope = (fall / 0.8).clamp(-0.5, 0.5).atan();
        p.pitch += (slope + goal.pitch - p.pitch) * (1. - (-dt * 9.).exp());
        p.settle(down, dt);
    }
}

/// Someone who sees a bot coming steps out of its way. Walking, they see
/// what is in front of them; standing, they may be looking elsewhere; and
/// everyone hears a bell.
fn warn(
    feed: &Feed,
    k: usize,
    who: usize,
    at: Vec3,
    walk: Vec3,
    bot: Vec3,
    rel: Vec3,
    belled: bool,
    sees: Option<bool>,
) {
    let speed = rel.length();
    if speed < 0.6 || crate::tumble::busy(feed, who) {
        return;
    }
    let to = (at - bot).with_y(0.);
    let arrives = to.dot(rel) / (speed * speed);
    let miss = to - rel * arrives;
    if !NOTICE.contains(&arrives) || miss.length() > BERTH {
        return;
    }
    let looking = if walk.length() > 0.4 {
        // It is ahead of them, within a good wide look.
        (-to).normalize_or_zero().dot(walk.normalize()) > 0.3
    } else {
        (who as u64 * 7 + k as u64 * 3 + feed.view.minute / 3) % 5 >= 2
    };
    if !(sees.unwrap_or(looking || belled)) {
        return;
    }
    let side = miss.try_normalize().unwrap_or_else(|| {
        let across = Vec3::Y.cross(rel / speed);
        if who % 2 == 0 { across } else { -across }
    });
    crate::tumble::step_aside(feed, who, side * (RADIUS + SHINS + 0.2 - miss.length()).clamp(0.35, 0.95));
}

/// What a body that ran into a bot comes away with.
pub struct Hit {
    /// Away from the bot.
    pub normal: Vec3,
    /// How far to move out along it.
    pub depth: f32,
    pub velocity: Vec3,
    pub closing: f32,
}

/// Something with weight and a round footprint, the driver's bot for one,
/// is at `at` moving at `velocity`. If it is into one of the town bots
/// they share the blow by weight: the bot is thrown, and may go over.
pub fn strike(feed: &Feed, at: Vec3, velocity: Vec3, mass: f32, radius: f32) -> Option<Hit> {
    let mut store = feed.bots.lock().ok()?;
    for k in 0..BODIES {
        let Some(bot) = feed.view.town_bots.get(k) else { continue };
        let p = &mut store.bots[k];
        let apart = (at - p.centre()).with_y(0.);
        let reach = radius + RADIUS;
        let dist = apart.length();
        if !p.live || dist >= reach || (at.y - p.at.y).abs() > 1.2 {
            continue;
        }
        let n = if dist > 1e-3 { apart / dist } else { Vec3::X };
        // A snag braces the wheels. Lean into it instead of dribbling
        // the other bot down the street while the island has it stuck.
        if let Some(snag) = bot.trip.as_ref().and_then(|t| t.stuck(feed.view.minute)) {
            let closing = -velocity.dot(n);
            let mut out = velocity;
            if closing > 0. {
                out += n * closing * if closing > 1.2 { BOUNCE } else { 1. };
                p.knocked(-n * closing.min(0.8) * 0.35);
                if snag.helper.is_none() && p.asked == 0.
                    && p.press(snag.cause, n, mass * closing)
                    && feed.input.try_send(Cmd::TownBotShunt(k, snag.at)).is_ok()
                {
                    p.asked = 1.;
                    p.vel += p.push_way(snag.cause) * 0.85;
                    p.hold = 0.45;
                }
            }
            return Some(Hit { normal: n, depth: reach - dist, velocity: out, closing });
        }
        let rel = velocity - p.vel;
        let closing = -rel.dot(n);
        let mut out = velocity;
        if closing > 0. {
            let bounce = if closing > 1.2 { BOUNCE } else { 1. };
            out += n * bounce * closing * MASS / (mass + MASS);
            let dv = -n * bounce * closing * mass / (mass + MASS);
            p.vel += dv;
            p.spin += (Quat::from_rotation_y(p.yaw) * Vec3::NEG_Z).cross(-n).y * closing * 0.8;
            p.knocked(dv);
            p.hold = p.hold.max(0.6);
            if dv.length() > UPSET && p.asked == 0. {
                p.asked = 3.;
                let _ = feed.input.try_send(Cmd::TownBotUpset(k, Struck::Visitor));
            }
        }
        // Each gives half the ground.
        let depth = (reach - dist) * 0.5;
        p.at -= n * depth;
        return Some(Hit { normal: n, depth, velocity: out, closing });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrong_side_and_a_single_ram_do_not_lift_a_box() {
        for side in [-1., 1.] {
            let mut p = Phys { side, tip: side * FRAC_PI_2, yaw: 1.3, ..default() };
            let way = p.push_way(Snagged::Tipped);
            assert!(way.dot(p.centre()) < -0.7);
            assert!(!p.press(Snagged::Tipped, way, 220.));
            assert_eq!(p.purchase, 0.);
            assert!(!p.press(Snagged::Tipped, -way, 220.));
            for _ in 0..10 {
                p.settle(true, 0.02);
            }
            assert!(p.tip.abs() < 1.4);
            for _ in 0..60 {
                p.settle(true, 0.02);
            }
            assert_eq!(p.tip, side * FRAC_PI_2);
            for _ in 0..50 {
                p.press(Snagged::Tipped, -way, 3.);
                p.settle(true, 0.02);
            }
            assert_eq!(p.purchase, 1.);
            assert!(p.tip.abs() < 0.75);
        }
    }

    #[test]
    fn a_knock_rocks_it_and_the_island_puts_it_on_its_side() {
        let mut p = Phys { live: true, ..default() };
        // A shove from its left: it rocks, and comes back upright.
        p.knocked(Vec3::X * 1.5);
        let mut most = 0f32;
        for _ in 0..120 {
            p.settle(false, 1. / 60.);
            most = most.max(p.rock.y.abs());
        }
        assert!((0.03..=0.3).contains(&most), "{most}");
        assert!(p.rock.length() < 0.02 && p.tip == 0. && !p.over());
        // Told it is down, it goes over away from the blow and stays there.
        for _ in 0..90 {
            p.settle(true, 1. / 60.);
        }
        assert_eq!(p.tip, -FRAC_PI_2);
        assert!(p.over());
        // On its side it rests on the ground, not in it.
        let low = [Vec3::new(HALF, 0., 0.), Vec3::new(-HALF, 0., 0.), Vec3::new(HALF, 0.7, 0.), Vec3::new(-HALF, 0.7, 0.)]
            .into_iter()
            .map(|c| (p.origin() + p.rotation() * c).y)
            .fold(f32::MAX, f32::min);
        assert!(low.abs() < 0.03, "{low}");
        // Somebody sets it up again.
        for _ in 0..120 {
            p.settle(false, 1. / 60.);
        }
        assert!(p.tip == 0. && !p.over());
    }

    fn open_street() -> Street {
        Street { boxes: vec![], cars: vec![], people: vec![], walls: None, sees: None }
    }

    /// Someone standing out in the open with nobody near them.
    fn bystander(feed: &Feed) -> (usize, Vec3) {
        let d = &feed.data;
        let walls = crate::scene::ground_footprints(d);
        let free = |p: Vec3| walls.iter().all(|f| crate::rover::into(f, p, 1.2).is_none());
        (0..d.people.len())
            .filter(|&i| {
                let (p, pose) = (&d.people[i], &feed.view.poses[i]);
                crate::tumble::meetable(feed, i) && !p.is_child() && p.age < 60 && pose.act != sim_core::Act::Travel
            })
            .find_map(|i| {
                let at = crate::location(feed, i);
                let g = ground(feed, at);
                let level = |p: Vec3| (ground(feed, p).y - g.y).abs() < 0.25;
                ((g.y - at.y).abs() < 0.3
                    && (-4..=4).all(|x| free(g + Vec3::X * x as f32) && level(g + Vec3::X * x as f32))
                    && (0..d.people.len()).all(|j| j == i || crate::location(feed, j).distance(at) > 5.))
                .then_some((i, at))
            })
            .expect("someone out in the open")
    }

    /// A bot whose way lies straight through somebody: they step aside if
    /// they see it, are nudged in the shins if they do not, and either way
    /// it gets round them and on to where it was going.
    #[test]
    #[ignore = "full island"]
    fn it_noses_into_whoever_does_not_see_it_and_goes_round() {
        let feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::EVERYONE), 3580);
        let (who, stood) = bystander(&feed);
        let run = |sees: bool| {
            crate::tumble::clear(&feed);
            let mut street = open_street();
            street.sees = Some(sees);
            let start = ground(&feed, stood + Vec3::X * 3.5);
            let mut p = Phys { live: true, at: start, place: start, ..default() };
            let mut recent = vec![];
            let mut nearest = f32::MAX;
            // Its place on the route goes by them at a bot's pace.
            for frame in 0..900 {
                let along = (3.5 - PACE * frame as f32 / 60.).max(-3.5);
                let goal = Goal { place: ground(&feed, stood + Vec3::X * along), yaw: FRAC_PI_2, pitch: 0., down: false, belled: false };
                street.people = vec![(who, crate::location(&feed, who), Vec3::ZERO)];
                p.drive(&feed, 9, &goal, &street, &mut recent, 1. / 60., 1. / 60.);
                crate::tumble::step(&feed, 1. / 60.);
                nearest = nearest.min(p.at.with_y(0.).distance(crate::location(&feed, who).with_y(0.)));
            }
            (p, nearest)
        };
        // Seen coming: they step out of its way and nothing touches.
        let (p, nearest) = run(true);
        assert_eq!(p.bumps, 0);
        let _ = nearest;
        assert!(p.at.x < stood.x - 3., "it went on by: {:?} {stood:?}", p.at);
        // Not seen: it noses into them, they keep or catch their feet, it
        // stops, thinks, and goes round.
        let (p, nearest) = run(false);
        assert_eq!(p.bumps, 1, "one bump, not one a frame");
        assert!(nearest > RADIUS + SHINS - 0.12, "never through them: {nearest}");
        assert!(p.at.x < stood.x - 3., "it got round them: {:?} {stood:?}", p.at);
        for _ in 0..1500 {
            crate::tumble::step(&feed, 0.02);
        }
        // Whether they have walked back yet is `tumble`'s business. They
        // kept their feet and are no further off than a step or two.
        let them = crate::tumble::body(&feed, who);
        assert!(them.is_none_or(|b| b.falls == 0), "{them:?}");
        assert!(crate::location(&feed, who).distance(stood) < 1.6);
    }

    /// The driver's bot, run into a town bot on its way, throws it, and the
    /// island then has it on its side until someone comes.
    #[test]
    #[ignore = "runs the island until a bot is out"]
    fn the_drivers_bot_knocks_one_over() {
        let mut feed = Feed::at(42, 400);
        let mut found = None;
        for _ in 0..3 * 1440 {
            let minute = feed.view.minute;
            let _ = feed.input.try_send(Cmd::Step);
            let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
            while feed.view.minute == minute {
                assert!(std::time::Instant::now() < end, "the island never stepped");
                std::thread::sleep(std::time::Duration::from_millis(2));
                feed.refresh();
            }
            let now = feed.view.minute;
            found = feed.view.town_bots.iter().position(|b| {
                b.trip.as_ref().is_some_and(|t| t.snag.is_none() && t.arrives().is_some_and(|a| a > now + 2))
                    && town_bot_pose(&feed.data, b, now as f64).rolling
            });
            if found.is_some() {
                break;
            }
        }
        let k = found.expect("a bot out on a clear run");
        // Not being watched, it is simply where the island has it.
        step(&feed, &[Vec3::splat(1e6)], 1. / 60., 0.);
        let p = seen(&feed, k).expect("it is drawn");
        let place = ground(&feed, world(town_bot_pose(&feed.data, &feed.view.town_bots[k], feed.view.visual_time()).xyz));
        assert!(p.at.distance(place) < 1., "{:?} {place:?}", p.at);
        // A gentle touch moves it and moves the other back; nothing more.
        let touch = strike(&feed, p.at + Vec3::X * 0.9, Vec3::NEG_X * 1., 45., 0.55).expect("they touch");
        assert!(touch.velocity.x > -1. && touch.closing > 0.9);
        assert!(seen(&feed, k).unwrap().vel.x < -0.3);
        assert!(strike(&feed, p.at + Vec3::X * 3., Vec3::NEG_X * 5., 45., 0.55).is_none(), "out of reach");
        // Flat out into its side.
        let at = seen(&feed, k).unwrap().at;
        let hit = strike(&feed, at + Vec3::X * 0.9, Vec3::NEG_X * 5., 45., 0.55).expect("they collide");
        assert!(hit.velocity.x > -3. && hit.normal.x > 0.9, "the bot gave it something back");
        assert!(seen(&feed, k).unwrap().vel.length() > UPSET);
        for _ in 0..500 {
            feed.refresh();
            if feed.view.town_bots[k].struck.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let bot = &feed.view.town_bots[k];
        assert_eq!(bot.struck, Some(Struck::Visitor));
        assert!(tipped(&feed, bot));
        let (text, trouble) = caption(&feed, bot, true);
        assert!(trouble && text.contains("knocked over"), "{text}");
        // Watched, it goes over where it was thrown and lies there.
        for _ in 0..180 {
            step_at(&feed, &[at], 1. / 60., 0., 1.);
        }
        let p = seen(&feed, k).unwrap();
        assert!(p.over() && p.vel.length() < 0.3, "{p:?}");
        assert!(p.at.x < at.x - 0.3, "thrown the way it was hit: {:?} {at:?}", p.at);
        let way = p.push_way(Snagged::Tipped);
        let mut rover = crate::rover::Rover::default();
        rover.line_up(&feed, p.centre() - way * 1.7, way);
        for tick in 0..240 {
            let (here, _, _) = rover.stage_drive(&feed, "W", 1. / 60.).unwrap();
            step_at(&feed, &[here], 1. / 60., 0., 1.);
            let body = seen(&feed, k).unwrap();
            if tick % 15 == 0 {
                println!("{tick} gap {:.2} tilt {:.2} purchase {:.2}", here.distance(body.centre()), body.tip, body.purchase);
            }
            if body.purchase >= 1. {
                break;
            }
        }
        for _ in 0..500 {
            feed.refresh();
            if feed.view.town_bots[k].struck.is_none() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(feed.view.town_bots[k].struck, None);
        for _ in 0..90 {
            step_at(&feed, &[at], 1. / 60., 0., 1.);
        }
        let p = seen(&feed, k).unwrap();
        assert!(p.just_freed() && p.tip == 0.);

    }
}
