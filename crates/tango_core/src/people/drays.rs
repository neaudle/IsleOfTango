// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Going by dray (`crate::dray`). Any grown-up with a long way to walk, whatever
//! it is for, who comes by one standing idle takes it, if that gets them there
//! a good deal sooner. They leave it where the road comes nearest, walk the
//! rest, and as likely as not come home in it.
//!
//! Anybody else on foot with a long way to go in the same direction waves to
//! one that comes by. The driver stops for them, waits while they climb on and
//! puts them down where the road comes nearest to wherever they are going. The
//! driver does know that: they are neighbours.
//!
//! Aboard they weigh what they weigh and feel what the bed does under them, by
//! the same sums as on the player's trailer (`lift`).

use super::balance::{Body, Culprit, mass};
use super::*;
use crate::dray::{Dray, NOSE, Thing, Trip, WIDE, spec};

/// A walk this long is worth driving, m along the way there, and one this
/// long worth a wave to somebody else who is.
const WORTH: f32 = 130.0;
const SHORT: f32 = 70.0;
/// It has to get them there in this share of the time.
const SOONER: f32 = 0.65;
/// How far anybody goes for one, m.
const FETCHES: f32 = 90.0;
/// How far off they wave to one, and how near it has to stop, m.
const HAILS: f32 = 34.0;
const COMES: f32 = 12.0;
/// And how near before they stop walking to wait for it, m.
const WAITS: f32 = 22.0;
/// Seconds of climbing on, and of getting off.
const CLIMBS: f32 = 0.9;
/// Seconds they give themselves to get to it.
const LATE: f32 = 40.0;
/// Down again, or left standing, they walk for this long, and having thought
/// about one and seen no use in it they think of something else for this
/// long, island seconds.
const LATER: f64 = 600.0;
const AGAIN: f64 = 450.0;
/// What a driver goes at, near enough, taking one bit of road with another, m/s.
const GOES: f32 = 5.5;
/// Seconds of getting in, turning it round in the road and getting out again.
const FUSS: f32 = 14.0;
/// More than this and they lose their hold, m/s.
const LOSES: f32 = 1.8;

/// Where the middle of the steering wheel is, in the dray's own frame.
pub const WHEEL: Vec3 = Vec3::new(0.0, 0.92, -1.08);
/// How far it is tipped away from the driver, radians, and how big it is, m.
pub const TILT: f32 = -0.6;
pub const RIM: f32 = 0.19;
/// How far round it goes for so much of the front wheels.
pub const GEARED: f32 = 1.6;
/// The top of the bench above the bed, m.
pub const BENCH: f32 = 0.34;

/// Somewhere to sit: where, from the middle of the bed, and which way they face.
struct Seat {
    at: Vec2,
    faces: Vec2,
}

const fn seat(x: f32, z: f32, fx: f32, fz: f32) -> Seat {
    Seat { at: Vec2::new(x, z), faces: Vec2::new(fx, fz) }
}

/// The bench first. The rest have their legs over the side or over the tail.
const SEATS: [Seat; 7] = [
    seat(0.0, -0.6, 0.0, -1.0),
    seat(-0.5, 0.05, -1.0, 0.0),
    seat(0.5, 0.05, 1.0, 0.0),
    seat(-0.5, 0.72, -1.0, 0.0),
    seat(0.5, 0.72, 1.0, 0.0),
    seat(-0.24, 1.28, 0.0, 1.0),
    seat(0.24, 1.28, 0.0, 1.0),
];

/// Somebody's place on a dray, from when they go over to it.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Berth {
    pub dray: usize,
    seat: usize,
    /// Where they are going, and which corner of its way they get down at.
    pub to: Vec2,
    pub(crate) off: usize,
    /// Where the driver was going when they thought so.
    bound: Vec2,
    /// Seconds of going over to it, and then of being on it, and of getting down.
    pub(crate) t: f32,
    pub(crate) down: Option<f32>,
    /// Seconds they have been wanting to get down.
    still: f32,
    was: Doing,
    set_out: [Vec3; 7],
    pull: lift::Pull,
    slip: f32,
}

impl Berth {
    pub fn drives(&self) -> bool {
        self.seat == 0
    }

    /// 0 sat there easily .. 1 about to come off.
    pub fn strain(&self) -> f32 {
        (self.slip / LOSES).clamp(0.0, 1.0)
    }

    pub fn pace(&self) -> f32 {
        self.pull.vel.length()
    }
}

impl Resident {
    /// Their place on a dray, from when they go over to it.
    pub fn berth(&self) -> Option<&Berth> {
        self.berth.as_ref()
    }

    /// At the wheel of one.
    pub fn driving(&self) -> bool {
        self.doing == Doing::Riding && self.berth.is_some_and(|b| b.drives())
    }
}

/// Which places are taken, or spoken for by somebody on the way over.
pub(super) fn taken(people: &[Resident]) -> Vec<(usize, usize)> {
    people.iter().filter_map(|p| p.berth.map(|b| (b.dray, b.seat))).collect()
}

/// Where they stand to get on or off this seat: right by it if there is room there.
fn foot(p: &Resident, seat: usize, b: &Rover, world: &World) -> Option<Vec2> {
    let (at, room) = (SEATS[seat].at, p.radius() + 0.22);
    let (side, tail) = (WIDE + room, NOSE + room);
    let far = |q: Vec2| {
        let there = b.pos + b.rot * Vec3::new(q.x, 0.0, q.y);
        there.xz()
    };
    let mut all = [Vec2::new(-side, at.y), Vec2::new(side, at.y), Vec2::new(at.x, tail), Vec2::new(at.x, -tail)].map(far);
    // Whoever drives gets in on the side they come to; the rest have a side.
    let from = if seat == 0 && p.doing != Doing::Riding { p.at() } else { far(at + SEATS[seat].faces * 0.8 + if seat == 0 { Vec2::X * 1.2 } else { Vec2::ZERO }) };
    all.sort_by(|a, b| a.distance(from).total_cmp(&b.distance(from)));
    all.into_iter().find(|&at| p.can_stand(world, at) && world.dry(at.x, at.y))
}

/// The nearest place with nobody in it and nothing lying there.
fn place(p: &Resident, k: usize, d: &Dray, taken: &[(usize, usize)], items: &[Item]) -> Option<usize> {
    let b = &d.body;
    let at = b.rot.inverse() * (p.pos - b.pos);
    let load = |q: Vec2| {
        items.iter().filter(|it| !it.carried && it.pos.distance_squared(b.pos) < 4.0).any(|it| {
            let l = b.rot.inverse() * (it.pos - b.pos);
            l.y > 0.0 && l.xz().distance(q) < 0.42 + it.half.x.max(it.half.z)
        })
    };
    let gap = |s: &usize| (SEATS[*s].at + SEATS[*s].faces * 0.8).distance(at.xz());
    (1..SEATS.len()).filter(|&s| !taken.contains(&(k, s)) && !load(SEATS[s].at)).min_by(|a, b| gap(a).total_cmp(&gap(b)))
}

/// Whether they would sooner go by dray than walk. True once they are on
/// their way over to one.
pub(super) fn look_out(p: &mut Resident, who: usize, taken: &mut Vec<(usize, usize)>, a: &mut Around, planned: &mut bool, dt: f32) -> bool {
    if a.drays.is_empty() || a.clock < p.walks_until || p.path.is_empty() || !lift::afoot(p) {
        return false;
    }
    let left = lift::walk_left(p);
    if left < SHORT {
        return false;
    }
    let to = p.path.last().copied().unwrap_or(p.door);
    for k in 0..a.drays.len() {
        let d = &mut a.drays[k];
        let gap = d.body.pos.distance(p.pos);
        let stands = d.stands();
        if let Some(trip) = d.trip.as_mut().filter(|t| !t.done && gap < HAILS) {
            let by = stands && gap < COMES;
            if trip.gone_by == Some(who) || !by && !trip.passes(d.body.pos.xz(), p.at()) {
                continue;
            }
            let Some(off) = trip.helps(p.at(), to) else { continue };
            let Some(seat) = place(p, k, &a.drays[k], taken, a.items) else { continue };
            let d = &mut a.drays[k];
            if by && taken.contains(&(k, 0)) {
                if foot(p, seat, &d.body, a.world).is_some() {
                    taken.push((k, seat));
                    let bound = d.trip.as_ref().map_or(to, |t| t.to);
                    go_over(p, k, seat, to, off, bound);
                    return true;
                }
                continue;
            }
            // It is going their way.
            p.gaze = Some(d.body.pos + Vec3::Y);
            if p.carrying.is_none() {
                p.beckon -= dt;
                if p.beckon <= 0.0 {
                    (p.beckon, p.wave) = (4.0, 1.6);
                }
            }
            let to = heading_to((d.body.pos - p.pos).xz());
            let Some(trip) = &mut d.trip else { continue };
            // Nearly there, they stand and wait for it.
            if trip.hail.get_or_insert((who, 0.0)).0 == who && gap < WAITS {
                p.speed = 0.0;
                p.turn(to, dt);
                return true;
            }
        } else if d.free() && !p.young && left > WORTH && gap < FETCHES && !*planned && a.clock >= p.weighs_up {
            if taken.iter().any(|t| t.0 == k) || foot(p, 0, &d.body, a.world).is_none() {
                continue;
            }
            (*planned, p.weighs_up) = (true, a.clock + AGAIN);
            let Some(mut trip) = Trip::plan(a.world, who, d.body.pos.xz(), to) else { continue };
            let others = others(a.drays, k);
            let d = &mut a.drays[k];
            if !trip.set_off(a.world, &d.body, &others) {
                continue;
            }
            let walks = (gap + trip.ends().distance(to)) * 1.2;
            if walks / p.pace() + trip.long() / GOES + FUSS > SOONER * left / p.pace() {
                continue;
            }
            d.trip = Some(trip);
            taken.push((k, 0));
            go_over(p, k, 0, to, usize::MAX, to);
            return true;
        }
    }
    false
}

/// The road the rest of them stand on.
fn others(drays: &[Dray], k: usize) -> Vec<Thing> {
    drays.iter().enumerate().filter(|(o, _)| *o != k).flat_map(|(_, d)| d.covers()).collect()
}

fn go_over(p: &mut Resident, dray: usize, seat: usize, to: Vec2, off: usize, bound: Vec2) {
    p.berth = Some(Berth { dray, seat, to, off, bound, t: 0.0, down: None, still: 0.0, was: p.doing, set_out: [Vec3::ZERO; 7], pull: Default::default(), slip: 0.0 });
    p.wave = 0.0;
    p.stuck = 0.0;
    p.path.clear();
    p.doing = Doing::Boarding;
}

/// Back to what they were doing, on their own feet. With nobody to drive it,
/// it goes nowhere.
fn walk_on(p: &mut Resident, drays: &mut [Dray], clock: f64) {
    p.body = None;
    let Some(b) = let_go(p, drays, clock) else { return };
    if p.chase.is_some() {
        chase::resume(p);
    } else {
        p.doing = if p.carrying.is_some() { b.was } else { Doing::Walking };
    }
}

/// Their place on it is free, and with no driver it is going nowhere.
pub(super) fn let_go(p: &mut Resident, drays: &mut [Dray], clock: f64) -> Option<Berth> {
    p.walks_until = clock + LATER;
    p.path.clear();
    p.target = None;
    p.stuck = 0.0;
    let b = p.berth.take()?;
    if let Some(d) = drays.get_mut(b.dray).filter(|_| b.drives()) {
        d.trip = None;
    }
    Some(b)
}

/// One step of getting on, sitting there or getting off.
pub(super) fn step(p: &mut Resident, a: &mut Around, dt: f32) {
    let Some(b) = p.berth else { return };
    p.reach = None;
    p.crouch = 0.0;
    match a.drays.get(b.dray) {
        None => walk_on(p, a.drays, a.clock),
        Some(_) if p.doing == Doing::Boarding => come_over(p, b, a, dt),
        // Taken from under them: they are where it left them.
        Some(d) if d.body.pos.distance(p.pos) > 4.0 => walk_on(p, a.drays, a.clock),
        Some(_) => sit(p, b, a, dt),
    }
    carry_along(p, a, dt);
}

/// What they have with them is on the bed behind the bench, or in their arms.
fn carry_along(p: &Resident, a: &mut Around, dt: f32) {
    if let (Some(b), Doing::Riding) = (p.berth.filter(|b| b.drives() && b.down.is_none() && b.t > CLIMBS), p.doing)
        && let Some(it) = p.carrying.and_then(|i| a.items.get_mut(i))
    {
        let r = &a.drays[b.dray].body;
        let to = Vec3::new(0.0, top(r) + it.half.y, 0.1 + it.half.x.min(it.half.z));
        let ease = 1.0 - (-14.0 * dt).exp();
        it.pos = (it.pos + r.vel * dt).lerp(r.pos + r.rot * to, ease);
        it.rot = it.rot.slerp(r.rot, ease);
        return;
    }
    lift::carry_along(p, a.items, dt);
}

fn top(b: &Rover) -> f32 {
    b.spec.body_offset.y + b.spec.body_half.y
}

/// Whether the straight way from here to there goes through the dray.
fn through(b: &Rover, from: Vec2, to: Vec2) -> bool {
    let back = b.rot.inverse();
    let local = |at: Vec2| (back * Vec3::new(at.x - b.pos.x, 0.0, at.y - b.pos.z)).xz();
    let (from, to) = (local(from), local(to));
    (1..12).any(|k| {
        let q = from.lerp(to, k as f32 / 12.0).abs();
        q.x < WIDE && q.y < NOSE
    })
}

/// Over to it, round the end if that is what it takes.
fn come_over(p: &mut Resident, mut b: Berth, a: &mut Around, dt: f32) {
    let d = &a.drays[b.dray];
    p.gaze = Some(d.body.pos + Vec3::Y * 0.6);
    b.t += dt;
    p.berth = Some(b);
    let gone = d.trip.as_ref().is_none_or(|t| t.done) || !d.stands() || b.t > LATE + if b.drives() { FETCHES } else { 0.0 } || p.stuck > 5.0;
    let there = foot(p, b.seat, &d.body, a.world).filter(|_| !gone);
    let Some(there) = there else {
        walk_on(p, a.drays, a.clock);
        p.shrug = 1.9;
        return;
    };
    if p.path.last().is_none_or(|end| end.distance(there) > 0.4) {
        p.path = path(a.world, p.at(), there, p.radius());
        let from = p.path.len().checked_sub(2).map_or(p.at(), |k| p.path[k]);
        if through(&d.body, from, there) {
            let room = p.radius() + 0.3;
            let corner = |x: f32, z: f32| (d.body.pos + d.body.rot * Vec3::new(x * (WIDE + room), 0.0, z * (NOSE + room))).xz();
            let round = [corner(-1.0, -1.0), corner(1.0, -1.0), corner(-1.0, 1.0), corner(1.0, 1.0)];
            let long = |c: &Vec2| c.distance(from) + c.distance(there) + if through(&d.body, from, *c) || through(&d.body, *c, there) { 9.0 } else { 0.0 };
            if let Some(&c) = round.iter().min_by(|a, b| long(a).total_cmp(&long(b))) {
                let n = p.path.len() - 1;
                p.path.insert(n, c);
            }
        }
    }
    let last = p.path.len() < 2;
    let next = p.path.first().copied().unwrap_or(there);
    if !p.walk(a.world, next, if last { 0.15 } else { p.corner(a.world) }, dt) {
        return;
    }
    if !last {
        p.path.remove(0);
        return;
    }
    p.speed = 0.0;
    p.path.clear();
    b.set_out = balance::stood(p, a.world);
    b.pull.vel = d.body.vel;
    b.t = 0.0;
    p.berth = Some(b);
    p.doing = Doing::Riding;
}

/// On it, for as long as it takes.
fn sit(p: &mut Resident, mut b: Berth, a: &mut Around, dt: f32) {
    if p.carrying.is_none() && p.chase.is_none() {
        // What they set out for may have changed on the way.
        let to = match p.wanted() {
            Target::Home => p.door,
            Target::Spot(s) => s.at,
        };
        if to.distance(b.to) > 25.0 && b.down.is_none() {
            think_again(&mut b, to, a);
        }
    }
    if let Some(trip) = a.drays[b.dray].trip.as_ref().filter(|t| !b.drives() && t.to != b.bound) {
        // The driver is off somewhere else. They stay on if that is any use to them.
        (b.bound, b.off) = (trip.to, trip.helps(a.drays[b.dray].body.pos.xz(), b.to).unwrap_or(0));
    }
    let d = &a.drays[b.dray];
    let body = &d.body;
    b.t += dt;
    let sat = seated(p, &b, body).map(|v| body.pos + body.rot * v);
    let vel = body.point_vel(sat[0]);
    let all = b.pull.feel(vel, body.rot, dt);
    b.slip = (b.slip + ((all.x.hypot(all.z) - 8.0).max(-2.5) + all.y.max(0.0) * 0.35) * dt).max(0.0);
    let settled = b.t > CLIMBS && b.down.is_none();
    if settled && (b.slip > LOSES || body.up().y < 0.5) {
        return come_off(p, sat, vel, a);
    }
    let there = d.trip.as_ref().is_none_or(|t| t.done || !b.drives() && t.reached(body.pos.xz(), b.off));
    b.still = if there && d.stands() { b.still + dt } else { 0.0 };
    // One after another, and not on top of each other.
    let turn = 0.4 + 0.35 * b.seat as f32;
    if settled && b.still > turn && (foot(p, b.seat, body, a.world).is_some() || b.still > 8.0) {
        b.down = Some(0.0);
        b.set_out = p.body.as_ref().map_or(b.set_out, Body::all);
    }
    let front = body.rot * SEATS[b.seat].faces.extend(0.06).xzy().normalize();
    let (to, k) = match b.down {
        Some(t) => {
            // Down, and off with whatever it is.
            let at = foot(p, b.seat, body, a.world).unwrap_or(sat[0].xz() + front.xz() * 1.2);
            p.pos = Vec3::new(at.x, a.world.height(at.x, at.y), at.y);
            p.heading = heading_to(front.xz());
            if t > CLIMBS {
                walk_on(p, a.drays, a.clock);
                if !b.drives() {
                    thanks::wave(p);
                }
                return;
            }
            b.down = Some(t + dt);
            (balance::stood(p, a.world), t / CLIMBS)
        }
        None => (sat, (b.t / CLIMBS).min(1.0)),
    };
    let k = k * k * (3.0 - 2.0 * k);
    let hop = Vec3::Y * ((k * std::f32::consts::PI).sin().max(0.0) * 0.07 * p.build.height);
    let at: [Vec3; 7] = std::array::from_fn(|i| b.set_out[i].lerp(to[i], k) + hop);
    p.body = Some(Body::posed(at, vel, front, Culprit::Nobody));
    p.pos = Vec3::new(at[0].x, a.world.height(at[0].x, at[0].z), at[0].z);
    p.heading = heading_to(front.xz());
    p.speed = 0.0;
    p.gaze = if b.drives() && settled {
        // The road, and whoever is at the side of it.
        Some(body.pos + body.rot * Vec3::new(body.steer * 14.0, 0.6, -16.0))
    } else {
        None
    };
    p.berth = Some(b);
}

/// They want to be somewhere else now. The driver goes there instead, and
/// anybody else gets down where that is no longer on the way.
fn think_again(b: &mut Berth, to: Vec2, a: &mut Around) {
    b.to = to;
    let others = others(a.drays, b.dray);
    let d = &mut a.drays[b.dray];
    let here = d.body.pos.xz();
    let Some(trip) = &mut d.trip else { return };
    if !b.drives() {
        b.off = trip.helps(here, to).unwrap_or(0);
    } else if let Some(mut other) = Trip::plan(a.world, trip.driver, here, to) {
        // With nowhere further on, they make the best of it here.
        other.set_off(a.world, &d.body, &others);
        *trip = other;
    } else {
        trip.done = true;
    }
}

/// How they sit, in the dray's own frame: hips, chest, head, hands and feet,
/// the left of each pair first.
fn seated(p: &Resident, b: &Berth, body: &Rover) -> [Vec3; 7] {
    let (h, k) = (p.build.height, p.build.bulk);
    let s = &SEATS[b.seat];
    let bed = top(body);
    let front = Vec3::new(s.faces.x, 0.0, s.faces.y);
    // As they see it, not as somebody in front of them does.
    let right = front.cross(Vec3::Y);
    let bench = if b.drives() { BENCH } else { 0.0 };
    let sway = b.pull.sway;
    let hips = Vec3::new(s.at.x, bed + bench + 0.085 * h, s.at.y);
    let lean = if b.drives() { 0.12 } else { -0.06 };
    let up = (Vec3::Y + sway * 1.6 + front * lean).normalize_or(Vec3::Y);
    let chest = hips + up * balance::SPINE * h;
    let head = chest + (up + Vec3::Y * 0.8 + sway * 1.2).normalize_or(Vec3::Y) * balance::NECK * h;
    let (hands, feet) = if b.drives() {
        // Both hands on the wheel, going round with it.
        let round = Quat::from_rotation_z(-body.steer * GEARED);
        let rim = |out: f32| WHEEL + Quat::from_rotation_x(TILT) * (round * Vec3::new(out * RIM, 0.04, 0.0));
        let foot = |out: f32| Vec3::new(out * 0.09 * h * k, bed + 0.05, (hips.z - 0.36 * h).max(0.1 * h + 0.12 - NOSE));
        ([rim(-1.0), rim(1.0)], [foot(-1.0), foot(1.0)])
    } else {
        let held = |out: f32| {
            let at = hips + right * out * 0.15 * h * k + front * 0.03 * h;
            Vec3::new(at.x, bed + body.spec.rails + 0.015, at.z)
        };
        // Their feet hang, kept up off the road.
        let road = body.wheels[2].compression - body.spec.strut - body.spec.wheel_radius;
        let foot = |out: f32| {
            let at = hips + right * out * 0.075 * h * k + front * 0.3 * h + sway * 0.25 * h;
            Vec3::new(at.x, (bed - 0.34 * h).max(road + 0.12), at.z)
        };
        ([held(-1.0), held(1.0)], [foot(-1.0), foot(1.0)])
    };
    [hips, chest, head, hands[0], hands[1], feet[0], feet[1]]
}

/// Off it, at whatever it was doing.
fn come_off(p: &mut Resident, at: [Vec3; 7], vel: Vec3, a: &mut Around) {
    let Some(b) = p.berth else { return };
    let body = &a.drays[b.dray].body;
    let (middle, front) = (body.pos, body.rot * SEATS[b.seat].faces.extend(0.0).xzy());
    let vel = vel + front * 1.4 + Vec3::Y * 1.2;
    walk_on(p, a.drays, a.clock);
    if let Some(it) = p.carrying.take().and_then(|i| a.items.get_mut(i)) {
        it.carried = false;
        it.kick(vel * 0.9 + Vec3::Y * 0.6);
    }
    (p.job, p.after, p.wave) = (None, None, 0.0);
    p.body = Some(Body::posed(at, vel, front, Culprit::Thing(middle)));
    p.heading = heading_to(front.xz());
    p.doing = Doing::Sprawled(0.0);
}

/// Every dray weighs what is sat on it as well.
pub(super) fn weigh(people: &[Resident], drays: &mut [Dray]) {
    let plain = spec();
    for (k, d) in drays.iter_mut().enumerate() {
        let (mut kg, mut middle) = (plain.mass, plain.balance * plain.mass);
        for p in people.iter().filter(|p| p.doing == Doing::Riding) {
            let Some(b) = p.berth.filter(|b| b.dray == k) else { continue };
            let on = (b.t / CLIMBS).min(1.0) * b.down.map_or(1.0, |t| 1.0 - (t / CLIMBS).min(1.0));
            let m = mass(&p.build) * on;
            let s = SEATS[b.seat].at;
            kg += m;
            middle += Vec3::new(s.x * 0.8, top(&d.body), s.y) * m;
        }
        if (kg - d.body.spec.mass).abs() > 1e-3 {
            (d.body.spec.mass, d.body.spec.balance) = (kg, middle / kg);
            d.body.stir();
        }
    }
}

/// Nobody and a dray are in the same place.
pub(crate) fn meet(people: &mut [Resident], world: &World, drays: &mut [Dray], dt: f32) {
    for (k, d) in drays.iter_mut().enumerate() {
        let it = &mut d.body;
        let reach = notice::reach(it);
        let by = balance::Culprit::Thing(it.pos);
        for p in people.iter_mut().filter(|p| p.outdoors() && p.body.is_none()) {
            // Whoever is getting on goes right up to it, and does not lean on it.
            if p.berth.is_some_and(|b| b.dray == k) && it.vel.length() < 0.5 {
                continue;
            }
            if p.at().distance(it.pos.xz()) < reach && p.level_with(it) && !balance::strike(p, world, it, by) {
                // One that size, coming, is hard to miss.
                notice::mind(p, world, it, true, dt);
            }
        }
    }
}
