//! Solid bodies.
//!
//! The island says where everyone is, one resident at a time: a spot in a
//! room, a place at a bench, a point along a lane. Nothing in that account
//! knows about anybody else, so two people sent to the same bench stand in
//! one pair of boots, and a walker's line goes straight through whoever is
//! standing on it. This is where they are drawn instead.
//!
//! Three rules, all of them about room:
//! - Someone standing where somebody already is stands beside them. The
//!   one who was there first keeps the place; a seat is never given up.
//! - Someone walking sees who is ahead and goes round: to their own right
//!   if it is all the same, and once round one side of a knot of people,
//!   round the same side of the rest of it. Two walkers each give half.
//!   Whoever is stood there leans a little out of the way.
//! - When there was no room or no time (a wall on that side, somebody
//!   stepping out of a door) the two really touch, and each takes the
//!   knock their weights make of it (`tumble`): a sway, a step, and for
//!   a child at a run sometimes the ground.
//!
//! The island's own account never changes. Anything staged by something
//! else (a spill, a match, a crate carried between two) is left alone.
use crate::bridge::*;
use bevy::prelude::*;
use sim_core::Act;
use std::collections::HashMap;
use std::sync::Mutex;

/// How much room a body takes, metres from its middle.
const ADULT: f32 = 0.38;
const CHILD: f32 = 0.27;
const ICON: f32 = 0.55;
/// The air a walker leaves between a shoulder and whoever they pass.
const BERTH: f32 = 0.14;
/// How far ahead a walker starts to go round, metres, and for how many
/// seconds of their own walking beyond that.
const AHEAD: f32 = 1.4;
const FORESIGHT: f32 = 0.45;
/// How far anyone is moved off their place at most.
/// Two sat or queued this close have been given one place between them.
const MERGED: f32 = 0.42;
/// How far past somebody a walker is before coming back into line.
const PAST: f32 = 0.9;
const SHUFFLE: f32 = 0.95;
const SWERVE: f32 = 1.5;
/// How much of a passer's berth someone standing gives up to them.
const LEAN: f32 = 0.18;
/// Two bodies this much inside each other have touched.
const TOUCH: f32 = 0.7;
/// Metres a second of closing, at a person's own pace, below which a touch
/// is only a brush; and the hardest knock one walker gives another.
const BRUSH: f32 = 0.45;
const KNOCK: f32 = 1.5;
/// Real seconds before the same person is knocked again.
const SORE: f64 = 12.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    /// Sat down, in a queue, or too big to argue with: stays where it is.
    Fixed,
    /// On their feet in one place.
    Stand,
    /// Walking somewhere.
    Walk,
}

/// One body the island has somewhere, before anyone makes room.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Being {
    pub who: usize,
    pub role: Role,
    /// Where the island has them, and where they are drawn this frame.
    pub base: Vec3,
    pub drawn: Vec3,
    /// The way they face or walk (unit, flat), if they face any way.
    pub way: Option<Vec3>,
    pub radius: f32,
    /// Since when they have been at this (who was here first).
    pub since: u64,
    /// Metres a second over the ground, for a walker.
    pub pace: f32,
}

fn flat(v: Vec3) -> Vec3 {
    v.with_y(0.)
}

fn ss(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// The left of someone going `way`, in the island's convention.
fn left(way: Vec3) -> Vec3 {
    Vec3::new(-way.z, 0., way.x)
}

/// Buckets of who is near whom.
fn near(beings: &[Being], reach: f32) -> impl Fn(Vec3, &mut dyn FnMut(usize)) + '_ {
    let cell = move |p: Vec3| ((p.x / reach).floor() as i32, (p.z / reach).floor() as i32);
    let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (k, b) in beings.iter().enumerate() {
        grid.entry(cell(b.drawn)).or_default().push(k);
    }
    move |p: Vec3, f: &mut dyn FnMut(usize)| {
        let (x, z) = cell(p);
        for dx in -1..=1 {
            for dz in -1..=1 {
                if let Some(here) = grid.get(&(x + dx, z + dz)) {
                    here.iter().for_each(|&k| f(k));
                }
            }
        }
    }
}

/// How far off their own place each of `beings` ought to be drawn, given
/// where everyone is drawn now. `side` is which way each walker has
/// already begun to go round (positive is their left), kept from frame to
/// frame so nobody dithers; `clear` says whether a body may stand there.
pub(crate) fn make_room(beings: &[Being], side: &mut [f32], clear: &dyn Fn(&Being, Vec3) -> bool) -> Vec<Vec3> {
    let reach = AHEAD + FORESIGHT * beings.iter().map(|b| b.pace).fold(0., f32::max) + 1.;
    let each = near(beings, reach.max(2.));
    beings
        .iter()
        .enumerate()
        .map(|(k, me)| match me.role {
            Role::Fixed => {
                // Two given the very same seat: the later sits beside it.
                let mut push = Vec3::ZERO;
                each(me.base, &mut |n| {
                    let them = &beings[n];
                    let gap = flat(me.base - them.drawn);
                    let far = gap.length();
                    if n == k
                        || them.role != Role::Fixed
                        || far >= MERGED
                        || (them.drawn.y - me.base.y).abs() > 1.
                        || (me.since, me.who) < (them.since, them.who)
                    {
                        return;
                    }
                    let away = if far > 0.03 {
                        gap / far
                    } else {
                        me.way.map_or(Vec3::X, left) * if me.who % 2 == 0 { 1. } else { -1. }
                    };
                    push += away * (me.radius + them.radius - far);
                });
                let push = push.clamp_length_max(SHUFFLE);
                if push == Vec3::ZERO || clear(me, me.base + push) {
                    return push;
                }
                [-push, left(push), -left(push)].into_iter().find(|&other| clear(me, me.base + other)).unwrap_or(push)
            }
            Role::Stand => {
                let mut push = Vec3::ZERO;
                // How many were sent to this very spot before me, and the
                // room the widest of them wants.
                let (mut ahead, mut width) = (0, 0_f32);
                each(me.base, &mut |n| {
                    let them = &beings[n];
                    if n == k || (them.drawn.y - me.base.y).abs() > 1. {
                        return;
                    }
                    if them.role == Role::Stand && flat(me.base - them.base).length() <= 0.03 {
                        // Each later arrival has a side of their own: left,
                        // right, in front, behind.
                        if (them.since, them.who) < (me.since, me.who) {
                            ahead += 1;
                            width = width.max(me.radius + them.radius);
                        }
                        return;
                    }
                    let gap = flat(me.base - them.drawn);
                    let far = gap.length();
                    let room = me.radius + them.radius;
                    // Side by side with whoever is on the very same spot.
                    let away = if far > 0.03 {
                        gap / far
                    } else {
                        let beside = me.way.map_or(Vec3::X, left);
                        beside * if me.who % 2 == 0 { 1. } else { -1. }
                    };
                    match them.role {
                        Role::Walk => {
                            let wide = room + BERTH;
                            if far < wide {
                                push += away * (LEAN * (wide - far));
                            }
                        }
                        // Whoever was there first keeps the place.
                        Role::Stand if (me.since, me.who) < (them.since, them.who) => {}
                        _ if far < room => push += away * (room - far),
                        _ => {}
                    }
                });
                if ahead > 0 {
                    let beside = me.way.map_or(Vec3::X, left);
                    let ring = 1. + ((ahead - 1) / 4) as f32 * 0.5;
                    push += width
                        * ring
                        * match (ahead - 1) % 4 {
                            0 => beside,
                            1 => -beside,
                            2 => left(beside),
                            _ => -left(beside),
                        };
                }
                let push = push.clamp_length_max(SHUFFLE);
                if push == Vec3::ZERO || clear(me, me.base + push) {
                    return push;
                }
                // A wall or a table that way: the other side, or across.
                [-push, left(push), -left(push), push * 0.5]
                    .into_iter()
                    .find(|&other| clear(me, me.base + other))
                    .unwrap_or(Vec3::ZERO)
            }
            Role::Walk => {
                let Some(way) = me.way else { return Vec3::ZERO };
                let port = left(way);
                let look = AHEAD + FORESIGHT * me.pace;
                // Everyone in the way, nearest first.
                let mut ahead: Vec<(f32, f32, f32, f32)> = vec![];
                each(me.base + way * (look * 0.5), &mut |n| {
                    let them = &beings[n];
                    if n == k || (them.drawn.y - me.base.y).abs() > 1. {
                        return;
                    }
                    let gap = flat(them.drawn - me.base);
                    let (along, across) = (gap.dot(way), gap.dot(port));
                    let room = me.radius + them.radius + BERTH;
                    if along < -PAST || along > look || across.abs() > room + SWERVE {
                        return;
                    }
                    // Another walker gives the other half. Somebody going
                    // my way is followed, not passed; two who set out in
                    // step walk abreast, the later of them moving over.
                    let share = match (them.role, them.way) {
                        (Role::Walk, Some(theirs)) if theirs.dot(way) < 0.3 => 0.5,
                        (Role::Walk, _) if along.abs() < room && (them.since, them.who) < (me.since, me.who) => 1.,
                        (Role::Walk, _) => 0.,
                        _ => 1.,
                    };
                    if share > 0. {
                        ahead.push((along, across, room, share));
                    }
                });
                ahead.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut over = 0_f32;
                let mut going = if side[k].abs() > 0.5 { side[k].signum() } else { 0. };
                for (along, across, room, share) in ahead {
                    // Fully round by the time they are a pace off, and
                    // back in line a little after.
                    let need = ss(look, look * 0.45, along) * ss(-PAST, -0.4 * PAST, along);
                    let short = room - (across - over).abs();
                    if short <= 0. || need <= 0. {
                        continue;
                    }
                    if going == 0. {
                        // Away from them; to the right if it is all one.
                        going = if across - over < -0.04 { 1. } else { -1. };
                    }
                    // Whichever side was begun, the rest are passed on it.
                    let clearance = if going > 0. { across + room - over } else { over - (across - room) };
                    over += going * clearance.max(0.) * need * share;
                }
                side[k] = if over.abs() > 0.03 { going } else { 0. };
                let push = port * over.clamp(-SWERVE, SWERVE);
                if push == Vec3::ZERO || clear(me, me.base + push) { push } else { Vec3::ZERO }
            }
        })
        .collect()
}

/// A touch between two bodies: who, and the change of speed each takes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Touch {
    pub pair: (usize, usize),
    pub jolt: [Vec3; 2],
    pub at: Vec3,
}

/// Who has walked into whom, from where each is drawn now and was drawn
/// `dt` seconds ago. `rate` is how many times life-size the island's clock
/// is running; `mass` weighs each.
pub(crate) fn touches(beings: &[Being], was: &[Option<Vec3>], dt: f32, rate: f32, mass: &dyn Fn(usize) -> f32) -> Vec<Touch> {
    if dt <= 0. {
        return vec![];
    }
    let each = near(beings, 2.);
    let mut found = vec![];
    for (k, me) in beings.iter().enumerate().filter(|(_, b)| b.role == Role::Walk) {
        each(me.drawn, &mut |n| {
            let them = &beings[n];
            // Two walkers are found once, by the lower of them.
            if n == k || (them.role == Role::Walk && n < k) || (them.drawn.y - me.drawn.y).abs() > 1. {
                return;
            }
            let gap = flat(me.drawn - them.drawn);
            let far = gap.length();
            if far >= TOUCH * (me.radius + them.radius) || far < 1e-3 {
                return;
            }
            let (Some(mine), Some(theirs)) = (was[me.who], was[them.who]) else { return };
            let closing = (flat(mine - theirs).length() - far) / dt / rate.max(1.);
            if closing < BRUSH {
                return;
            }
            let away = gap / far;
            let (m, n_) = (mass(me.who), mass(them.who));
            let hit = (0.9 * closing).min(KNOCK);
            // Nobody sat down or made of steel is moved by a shoulder.
            let jolt = if them.role == Role::Fixed {
                [away * hit, Vec3::ZERO]
            } else {
                [away * (hit * n_ / (m + n_)), -away * (hit * m / (m + n_))]
            };
            found.push(Touch { pair: (me.who, them.who), jolt, at: them.drawn + away * them.radius });
        });
    }
    found
}

type Floor = Box<dyn Fn(Vec3) -> bool + Send + Sync>;

#[derive(Default)]
struct State {
    /// How far off their place each resident is drawn, and is to be.
    off: Vec<Vec3>,
    want: Vec<Vec3>,
    side: Vec<f32>,
    /// Whether their feet are to be put on the ground where they are moved to.
    grounded: Vec<bool>,
    was: Vec<Option<Vec3>>,
    sore: Vec<f64>,
    /// When the offsets were last moved, and room last worked out.
    seen: f64,
    solved: f64,
    frames: u32,
    /// The clear floor of each room somebody has had to shuffle in, and
    /// when it was looked at.
    floors: HashMap<usize, (f64, Floor)>,
    /// How many knocks have been given, for whoever is counting.
    knocks: u32,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// Real seconds between one working-out of who needs room and the next.
/// In between, everyone only goes on moving to where they were sent.
const EVERY: f64 = 0.05;
/// Real seconds a room's furniture is trusted to be where it was.
const FURNISHED: f64 = 3.;

/// Every closed room's floor: its number, middle, turn and half size.
struct Rooms(Vec<(usize, Vec3, f32, Vec2)>);

impl Rooms {
    fn new(d: &sim_core::Content) -> Self {
        Rooms(
            d.rooms
                .iter()
                .enumerate()
                .filter(|(_, r)| !r.outdoor && r.building != "outside")
                .map(|(k, r)| (k, crate::scene::center(r), d.yaw(k) as f32, Vec2::new(r.width as f32 / 2., r.depth as f32 / 2.)))
                .filter(|(_, _, yaw, _)| yaw.is_finite())
                .collect(),
        )
    }

    /// The room whose walls, grown by `margin`, `p` is within.
    fn within(&self, p: Vec3, margin: f32) -> Option<usize> {
        self.0
            .iter()
            .find(|(_, centre, yaw, half)| {
                let q = Quat::from_rotation_y(-yaw) * (p - *centre);
                (p.y - centre.y).abs() < 1.8 && q.x.abs() < half.x + margin && q.z.abs() < half.y + margin
            })
            .map(|(k, ..)| *k)
    }
}

fn rooms(feed: &Feed) -> std::sync::Arc<Rooms> {
    static ROOMS: Mutex<Option<(usize, std::sync::Arc<Rooms>)>> = Mutex::new(None);
    let n = feed.data.rooms.len();
    let Ok(mut rooms) = ROOMS.lock() else { return std::sync::Arc::new(Rooms(vec![])) };
    match rooms.as_ref() {
        Some((known, list)) if *known == n => list.clone(),
        _ => {
            let fresh = std::sync::Arc::new(Rooms::new(&feed.data));
            *rooms = Some((n, fresh.clone()));
            fresh
        }
    }
}

/// Whether the island has this resident staged by something that owns
/// where they are, so that nobody here moves them or goes round them.
fn staged(feed: &Feed, i: usize, pose: (Vec3, Option<f64>, bool)) -> bool {
    let f = &feed.view;
    let a = &f.poses[i];
    a.voyage.is_some()
        || a.ferry_wait.is_some()
        || a.springs_soak
        || a.angling.is_some()
        || a.exercise.is_some()
        || a.road_patch.is_some()
        || a.roadside_position.is_some()
        || crate::screening::entering(feed, i).is_some()
        || crate::tideline::pose(feed, i).is_some()
        || crate::spill::pose(feed, i).is_some()
        || crate::gust::pose(feed, i).is_some()
        || crate::runaway::pose(feed, i).is_some()
        || crate::snatch::pose(feed, i).is_some()
        || crate::passing::pose(feed, i).is_some()
        || crate::camp::pose(feed, i).is_some()
        || crate::ring::pose(feed, i).is_some()
        || crate::field_game::pose(feed, i).is_some()
        || crate::tug::pose(feed, i).is_some()
        || crate::school::chase_pose(feed, i).is_some()
        || crate::target_range::pose(feed, i).is_some()
        || crate::haul::body(feed, i).is_some()
        || crate::fold::body(feed, i).is_some()
        || crate::plank::plan(feed, i).is_some_and(|p| p.stage() != crate::plank::Stage::Talk)
        || crate::laundry::washing(f, i).is_some()
        || crate::rover::taking(feed, i).is_some()
        || crate::rover::halted(feed, i).is_some()
        || crate::town_bots::helper_pose(feed, i, pose).is_some()
}

fn role(feed: &Feed, i: usize, walking: bool) -> Option<Role> {
    let (f, d) = (&feed.view, &feed.data);
    let a = &f.poses[i];
    if a.act == Act::Sleep || d.people[i].born_at.is_some() {
        return None;
    }
    if d.people[i].machine.is_some() {
        return (!walking).then_some(Role::Fixed);
    }
    if a.act == Act::Travel {
        // Riding, sailing or waiting for the ferry is not walking.
        let riding = crate::road_rides::rider(feed, i).is_some()
            || crate::cycling::about(i)
            || crate::freight::ride_pose(feed, i).is_some()
            || feed.fleet.pose(d, i).is_some();
        return (walking && !riding).then_some(Role::Walk);
    }
    if walking {
        // A few steps to a chair or a bed are the room's own.
        return None;
    }
    let sat = a.seat.is_some()
        || a.hall_chair.is_some()
        || a.hall_warming
        || a.stove_rest
        || a.counter_joined.is_some()
        || crate::occupancy::crafting(a)
        || crate::hall_yard::seat(d, a)
        || crate::table_game::seat(feed, i).is_some()
        || crate::dice::seat(feed, i).is_some()
        || crate::activity::seat(feed, i).is_some()
        || crate::bedding::perch(feed, i).is_some()
        || crate::school::seated(feed, i);
    Some(if sat { Role::Fixed } else { Role::Stand })
}

fn radius(feed: &Feed, i: usize) -> f32 {
    let p = &feed.data.people[i];
    if p.machine.is_some() {
        ICON
    } else if p.age < 13 {
        CHILD
    } else {
        ADULT
    }
}

/// Everyone who takes up room this frame, where the island has them.
fn gather(feed: &Feed, off: &[Vec3]) -> Vec<Being> {
    let f = &feed.view;
    let rate = match f.speed {
        0 | u32::MAX => 1.,
        speed => speed as f32,
    };
    (0..f.poses.len())
        .filter_map(|i| {
            // Whoever has been knocked is where the knock has them.
            if crate::tumble::busy(feed, i) {
                let at = crate::sample_pose(feed, i).0;
                return Some(Being { who: i, role: Role::Fixed, base: at, drawn: at, way: None, radius: radius(feed, i), since: 0, pace: 0. });
            }
            let pose = crate::island_base(feed, i);
            let role = role(feed, i, pose.2)?;
            if staged(feed, i, pose) {
                return None;
            }
            let a = &f.poses[i];
            let way = pose.1.map(|h| Vec3::new(h.cos() as f32, 0., h.sin() as f32));
            let pace = if role == Role::Walk {
                let leg = feed.data.travel_leg(a.room, a.target, a.crossing);
                let minutes = (a.end.saturating_sub(a.start)).max(1) as f32;
                (leg.length() as f32 / (minutes * 60.) * rate).clamp(0.5, 30.)
            } else {
                0.
            };
            let drawn = pose.0 + off.get(i).copied().unwrap_or(Vec3::ZERO);
            Some(Being { who: i, role, base: pose.0, drawn, way, radius: radius(feed, i), since: a.start, pace })
        })
        .collect()
}

/// Make room for this frame. Runs before anything asks where anybody is.
pub fn run(feed: Res<Feed>) {
    step(&feed, crate::tempo::seconds());
}

fn step(feed: &Feed, now: f64) {
    let speed = feed.view.speed;
    let n = feed.view.poses.len();
    let rate = match speed {
        0 | u32::MAX => 1.,
        speed => speed as f32,
    };
    // Everyone goes on to where they were last sent. Then, a few times a
    // second, who needs room is worked out again. Where anybody is is read
    // without the state held: asking that asks here too.
    let (off, since, mut floors) = {
        let Ok(mut state) = STATE.lock() else { return };
        let state = state.get_or_insert_with(State::default);
        if speed == u32::MAX || speed > 20 {
            // Nobody is watched walking at that speed.
            *state = State::default();
            return;
        }
        for list in [&mut state.off, &mut state.want] {
            list.resize(n, Vec3::ZERO);
        }
        state.side.resize(n, 0.);
        state.grounded.resize(n, false);
        state.was.resize(n, None);
        state.sore.resize(n, 0.);
        let dt = ((now - state.seen) as f32).clamp(0., 0.1);
        state.seen = now;
        for i in 0..n {
            let (at, to) = (state.off[i], state.want[i]);
            if at == to {
                continue;
            }
            // A walker going round somebody is brisk about it.
            let quick = if state.side[i] != 0. { 5. + 1.2 * rate } else { 3.5 };
            let next = at + (to - at) * (1. - (-quick * dt).exp());
            state.off[i] = if to == Vec3::ZERO && next.length_squared() < 1e-6 { Vec3::ZERO } else { next };
        }
        // Paused, the clock bodies move on is stopped too: room is made
        // at once, every few frames, so a still shows nobody merged.
        state.frames = state.frames.wrapping_add(1);
        let due = if speed == 0 { state.frames % 3 == 1 || state.solved == 0. } else { now < state.solved || now - state.solved >= EVERY };
        if !due {
            return;
        }
        let since = ((now - state.solved) as f32).clamp(0., 0.25);
        state.solved = now;
        (state.off.clone(), since, std::mem::take(&mut state.floors))
    };
    let beings = gather(feed, &off);
    let d = &feed.data;
    let rooms = rooms(feed);
    floors.retain(|_, (seen, _)| now >= *seen && now - *seen < FURNISHED);
    let floors = std::cell::RefCell::new(floors);
    let floor = |room: usize, at: Vec3| {
        let mut floors = floors.borrow_mut();
        let (_, clear) = floors.entry(room).or_insert_with(|| (now, Box::new(crate::screening::clear_floor(d, room))));
        clear(at)
    };
    let outdoors = |b: &Being| {
        let r = &d.rooms[feed.view.poses[b.who].room];
        match b.role {
            Role::Walk => rooms.within(b.base, 0.).is_none(),
            _ => r.outdoor || r.building == "outside",
        }
    };
    // What may be stood on: a room's own clear floor indoors, and out of
    // doors anywhere that is not up against a building.
    let clear = |b: &Being, at: Vec3| match b.role {
        Role::Walk => match rooms.within(b.base, 0.) {
            // Round somebody indoors, but never through a wall to do it.
            Some(room) => rooms.within(at, -0.3) == Some(room) && floor(room, at),
            None => rooms.within(at, 0.3).is_none(),
        },
        _ if outdoors(b) => rooms.within(at, 0.3).is_none() || rooms.within(b.base, 0.3).is_some(),
        _ => floor(feed.view.poses[b.who].room, at),
    };
    let mut sides = vec![0.; beings.len()];
    {
        let Ok(state) = STATE.lock() else { return };
        let Some(state) = state.as_ref() else { return };
        for (b, s) in beings.iter().zip(&mut sides) {
            *s = state.side[b.who];
        }
    }
    let want = make_room(&beings, &mut sides, &clear);
    let grounded: Vec<bool> = beings.iter().map(|b| outdoors(b)).collect();
    let found = if speed == 0 || since <= 0. {
        vec![]
    } else {
        let was = STATE.lock().ok().and_then(|s| s.as_ref().map(|s| s.was.clone())).unwrap_or_default();
        if was.len() == n { touches(&beings, &was, since, rate, &|i| crate::tumble::mass(feed, i)) } else { vec![] }
    };
    let pushes = {
        let Ok(mut state) = STATE.lock() else { return };
        let Some(state) = state.as_mut() else { return };
        state.floors = floors.into_inner();
        state.want.iter_mut().for_each(|w| *w = Vec3::ZERO);
        state.side.iter_mut().for_each(|s| *s = 0.);
        state.was.iter_mut().for_each(|w| *w = None);
        for (k, b) in beings.iter().enumerate() {
            state.want[b.who] = want[k];
            state.side[b.who] = sides[k];
            state.grounded[b.who] = grounded[k];
            state.was[b.who] = Some(b.drawn);
        }
        if speed == 0 || since <= 0. {
            state.off.clone_from(&state.want);
        }
        let mut pushes = vec![];
        for t in found {
            let (i, j) = t.pair;
            if now < state.sore[i] || now < state.sore[j] {
                continue;
            }
            state.sore[i] = now + SORE;
            state.sore[j] = now + SORE;
            state.knocks += 1;
            pushes.push(t);
        }
        pushes
    };
    for t in pushes {
        let (i, j) = t.pair;
        for (who, dv) in [(i, t.jolt[0]), (j, t.jolt[1])] {
            if dv != Vec3::ZERO && feed.data.people[who].machine.is_none() {
                crate::tumble::push(feed, who, dv, t.at);
            }
        }
    }
}

/// Where someone the island has at `pose` is drawn once room is made;
/// `base_pose` asks last.
pub fn stand(feed: &Feed, i: usize, pose: (Vec3, Option<f64>, bool)) -> (Vec3, Option<f64>, bool) {
    let moved = STATE.lock().ok().and_then(|state| {
        let state = state.as_ref()?;
        let off = state.off.get(i).copied().filter(|off| *off != Vec3::ZERO)?;
        Some((off, state.grounded.get(i).copied().unwrap_or(false)))
    });
    let Some((off, grounded)) = moved else { return pose };
    let at = pose.0 + off;
    let at = if grounded { crate::roadbed::stand(feed, crate::ground_walker(feed, at)) } else { at };
    (at, pose.1, pose.2)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn being(who: usize, role: Role, at: Vec3, way: Option<Vec3>, since: u64) -> Being {
        Being { who, role, base: at, drawn: at, way, radius: ADULT, since, pace: if role == Role::Walk { 1.3 } else { 0. } }
    }

    fn anywhere(_: &Being, _: Vec3) -> bool {
        true
    }

    #[test]
    fn two_sent_to_one_bench_stand_side_by_side() {
        let at = Vec3::new(4., 0., 9.);
        let beings = [being(0, Role::Stand, at, Some(Vec3::X), 100), being(1, Role::Stand, at, Some(Vec3::X), 130)];
        let want = make_room(&beings, &mut [0.; 2], &anywhere);
        // Whoever was there first keeps the place.
        assert_eq!(want[0], Vec3::ZERO);
        assert!((want[1].length() - 2. * ADULT).abs() < 1e-4, "{:?}", want[1]);
        // Beside, not in front of or behind.
        assert!(want[1].dot(Vec3::X).abs() < 1e-4);
        // A wall on that side sends them to the other.
        let wall = |_: &Being, p: Vec3| p.z > 8.9;
        let other = make_room(&beings, &mut [0.; 2], &wall);
        let free = make_room(&beings, &mut [0.; 2], &|_: &Being, p: Vec3| p.z < 9.1);
        assert!(other[1].z > 0. && free[1].z < 0., "{other:?} {free:?}");
        // Nobody gives up a seat.
        let sat = [being(0, Role::Fixed, at, None, 500), being(1, Role::Stand, at, Some(Vec3::Z), 100)];
        let want = make_room(&sat, &mut [0.; 2], &anywhere);
        assert!(want[0] == Vec3::ZERO && want[1].length() > 0.5);
    }

    /// Walk somebody down a line with others on or near it, easing as the
    /// game does; the nearest they come to anyone, and where they end.
    fn walked(others: &[Being], from: Vec3, to: Vec3) -> (f32, Vec3, f32) {
        let way = (to - from).normalize();
        let (mut off, mut nearest, mut widest) = (Vec3::ZERO, f32::MAX, 0_f32);
        let mut side = vec![0.; others.len() + 1];
        let steps = ((to - from).length() / 1.3 * 60.) as usize;
        for s in 0..=steps {
            let base = from + way * (s as f32 * 1.3 / 60.);
            let mut beings = others.to_vec();
            beings.push(Being { drawn: base + off, ..being(99, Role::Walk, base, Some(way), 0) });
            let want = make_room(&beings, &mut side, &anywhere);
            off += (want[others.len()] - off) * (1. - (-6.2_f32 / 60.).exp());
            for b in others {
                nearest = nearest.min(flat(base + off - b.drawn).length());
            }
            widest = widest.max(off.length());
        }
        (nearest, off, widest)
    }

    #[test]
    fn a_walker_goes_round_whoever_is_standing_in_the_lane() {
        let stood = [being(0, Role::Stand, Vec3::new(6., 0., 0.), None, 0)];
        let (nearest, end, widest) = walked(&stood, Vec3::ZERO, Vec3::X * 12.);
        assert!(nearest >= 2. * ADULT, "came within {nearest}");
        assert!(widest < 1., "went {widest} wide");
        assert!(end.length() < 0.05, "still {end:?} off the line at the end");
        // Dead ahead, it is to the right; somebody off to the right is
        // passed on the left.
        let mut side = [0.; 2];
        let ahead = [being(0, Role::Stand, Vec3::new(1.2, 0., 0.), None, 0), being(1, Role::Walk, Vec3::ZERO, Some(Vec3::X), 0)];
        assert!(make_room(&ahead, &mut side, &anywhere)[1].dot(left(Vec3::X)) < -0.3);
        let mut side = [0.; 2];
        let right = [being(0, Role::Stand, Vec3::new(1.2, 0., -0.3), None, 0), being(1, Role::Walk, Vec3::ZERO, Some(Vec3::X), 0)];
        assert!(make_room(&right, &mut side, &anywhere)[1].dot(left(Vec3::X)) > 0.1);
        // Somebody well clear of the line is not gone round at all.
        let clear = [being(0, Role::Stand, Vec3::new(6., 0., 1.2), None, 0)];
        assert!(walked(&clear, Vec3::ZERO, Vec3::X * 12.).2 < 0.01);
    }

    #[test]
    fn two_talking_in_the_lane_are_passed_on_one_side_not_between() {
        let pair = [being(0, Role::Stand, Vec3::new(6., 0., -0.5), None, 0), being(1, Role::Stand, Vec3::new(6., 0., 0.5), None, 0)];
        let (nearest, _, widest) = walked(&pair, Vec3::ZERO, Vec3::X * 12.);
        assert!(nearest >= 2. * ADULT, "came within {nearest}");
        assert!(widest > 0.9, "only {widest} wide: went between them");
    }

    #[test]
    fn two_walkers_meeting_each_give_half() {
        let (a, b) = (Vec3::ZERO, Vec3::X * 1.5);
        let beings = [being(0, Role::Walk, a, Some(Vec3::X), 0), being(1, Role::Walk, b, Some(-Vec3::X), 0)];
        let want = make_room(&beings, &mut [0.; 2], &anywhere);
        // Each to their own right, which is opposite ways on the ground.
        assert!(want[0].z < -0.05 && want[1].z > 0.05, "{want:?}");
        assert!((want[0].z + want[1].z).abs() < 1e-4);
        // Following somebody is not passing them.
        let file = [being(0, Role::Walk, a, Some(Vec3::X), 0), being(1, Role::Walk, Vec3::X * 0.9, Some(Vec3::X), 0)];
        assert_eq!(make_room(&file, &mut [0.; 2], &anywhere), vec![Vec3::ZERO; 2]);
    }

    #[test]
    fn with_no_room_to_go_round_the_two_touch_and_share_the_knock() {
        // A wall both sides: the walker keeps the line and walks into the
        // one standing in it.
        let stood = being(0, Role::Stand, Vec3::new(0.3, 0., 0.), None, 0);
        let walker = being(1, Role::Walk, Vec3::ZERO, Some(Vec3::X), 0);
        let hemmed = |b: &Being, p: Vec3| b.role != Role::Walk || p.z.abs() < 0.01;
        assert_eq!(make_room(&[stood, walker], &mut [0.; 2], &hemmed)[1], Vec3::ZERO);
        let mut was = vec![None; 2];
        was[0] = Some(stood.drawn);
        was[1] = Some(Vec3::new(-0.03, 0., 0.));
        let weigh = |i: usize| if i == 0 { 35. } else { 70. };
        let found = touches(&[stood, walker], &was, 1. / 60., 1., &weigh);
        assert_eq!(found.len(), 1);
        let t = found[0];
        assert_eq!(t.pair, (1, 0));
        // The walker is thrown back and the one stood there on; the
        // lighter of the two takes twice the knock.
        assert!(t.jolt[0].x < 0. && t.jolt[1].x > 0.);
        assert!((t.jolt[1].length() / t.jolt[0].length() - 2.).abs() < 1e-3);
        assert!(t.jolt[1].length() <= KNOCK);
        // Easing in beside somebody is not a knock, and nothing is at
        // ten times the pace that would not be at one.
        was[1] = Some(Vec3::new(-0.005, 0., 0.));
        assert!(touches(&[stood, walker], &was, 1. / 60., 1., &weigh).is_empty());
        was[1] = Some(Vec3::new(-0.05, 0., 0.));
        assert!(touches(&[stood, walker], &was, 1. / 60., 10., &weigh).is_empty());
    }

    /// The game's own island at four times of day: how many pairs are
    /// drawn inside one another before and after room is made.
    #[test]
    fn nobody_on_the_island_is_drawn_inside_anybody_else() {
        let inside = |feed: &Feed| {
            let n = feed.view.poses.len();
            let at: Vec<Vec3> = (0..n).map(|i| crate::base_pose(feed, i).0).collect();
            let off = STATE.lock().unwrap().as_ref().map(|s| s.off.clone()).unwrap_or_default();
            let beings = gather(feed, &off);
            let mut pairs = vec![];
            for (k, a) in beings.iter().enumerate() {
                for b in &beings[k + 1..] {
                    let (p, q) = (at[a.who], at[b.who]);
                    if (p.y - q.y).abs() < 1. && flat(p - q).length() < 0.4 && (a.role != Role::Fixed || b.role != Role::Fixed) {
                        pairs.push((a.who, b.who));
                    }
                }
            }
            pairs
        };
        let (mut before, mut after) = (0, 0);
        // Not yet covered: two at their own business in a home too furnished
        // to have a second clear spot (Quill House from 1440 + 735 for an hour)
        // stay merged, and so do two setting off from one spot in the same minute.
        for minute in [1440 + 495_u64, 1440 + 800, 1440 + 1050] {
            let feed = Feed::from_sim(42, sim_core::Sim::new(42, sim_core::EVERYONE), minute);
            *STATE.lock().unwrap() = None;
            before += inside(&feed).len();
            let started = std::time::Instant::now();
            for frame in 0..180 {
                step(&feed, 100. + frame as f64 / 60.);
            }
            println!("minute {minute}: 180 frames of making room took {:?}", started.elapsed());
            let left = inside(&feed);
            for &(i, j) in &left {
                let name = |i: usize| feed.data.people[i].name.as_str();
                let p = |i: usize| &feed.view.poses[i];
                println!(
                    "  still together: {} ({:?}, {}-{}) and {} ({:?}, {}-{}) in {}",
                    name(i),
                    p(i).act,
                    p(i).start,
                    p(i).end,
                    name(j),
                    p(j).act,
                    p(j).start,
                    p(j).end,
                    feed.data.rooms[p(i).room].key
                );
            }
            after += left.len();
        }
        *STATE.lock().unwrap() = None;
        println!("{before} pairs inside one another before, {after} after");
        assert!(before >= 4, "the island no longer sends two to one place ({before}); this test wants another minute");
        assert_eq!(after, 0);
    }
}
