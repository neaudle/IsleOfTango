// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The island truck. It meets the boats: out from the depot yard to the
//! Narrows Slip and back, four times a day, with whoever wants to go
//! sitting in the bed (`people::lift`).
//!
//! It follows a line laid along the road, rear axle on the line, with its
//! own weight, brakes and springs. It goes round what it can and waits
//! behind what it cannot. A rover that hails it from the roadside, or is
//! plainly in trouble there, gets a neighbour climbing down to help and,
//! if it wants one, a rope to wherever the truck is going.
//!
//! The hours are constants, so anybody working out a journey can use them
//! without asking where the truck is (`catch`).

use crate::cargo::{self, Item, Solid};
use crate::game::events::TruckEvent;
use crate::game::{DAY, Event, Game, TIME_RATE};
use crate::gesture::Gesture;
use crate::island::{SLIP_EAST, SLIP_WEST};
use crate::people::{self, heading_to};
use crate::rover::{Controls, GRAVITY, Rover, STEP};
use crate::winch::Hook;
use crate::world::World;
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Its two ends: the depot yard and the Narrows Slip.
pub const YARD: usize = 0;
pub const SLIP: usize = 1;
/// When it leaves each of them, minutes of the day. The boats it meets land
/// at 9:10, 13:10, 17:10 and 21:10 and sail at 10:00, 14:00 and 18:00, and
/// it is a good half hour on foot between the truck and the deck.
pub const LEAVES: [[f32; 4]; 2] = [[462.0, 702.0, 942.0, 1190.0], [600.0, 840.0, 1080.0, 1295.0]];
/// Island minutes the run takes, with somebody or other in the road.
pub const RIDE: f32 = 88.0;
/// It can be got into this long before it goes, and its driver is at the
/// wheel by the second of these.
pub const OPEN: f32 = 16.0;
pub const AT_WHEEL: f32 = 7.0;
/// Anybody this near a stop would think of the truck, m.
const NEAR: f32 = 270.0;

/// Its own frame: the middle of the rear axle on the ground, x to its
/// right, z towards the tail.
pub const WHEELBASE: f32 = 2.4;
pub const TRACK: f32 = 0.72;
pub const WHEEL_RADIUS: f32 = 0.33;
pub const NOSE: f32 = 3.1;
pub const TAIL: f32 = 1.1;
pub const HALF_WIDTH: f32 = 0.86;
pub const FLOOR: f32 = 0.78;
pub const SIDES: f32 = 1.18;
pub const CAB: (f32, f32) = (-3.1, -1.62);
pub const CAB_TOP: f32 = 2.42;
pub const CAB_FLOOR: f32 = 0.55;
/// Where its tow rope is made fast.
pub const HITCH: Vec3 = Vec3::new(0.0, 0.5, TAIL + 0.03);
/// Where people sit: their feet, and which way they face off its nose. The
/// driver, the one beside, then the benches down either side of the bed.
pub const SEATS: [(Vec3, f32); 7] = [
    (Vec3::new(-0.4, CAB_FLOOR, -2.72), 0.0),
    (Vec3::new(0.4, CAB_FLOOR, -2.72), 0.0),
    (Vec3::new(-0.02, FLOOR, -1.1), std::f32::consts::FRAC_PI_2),
    (Vec3::new(0.02, FLOOR, -0.7), -std::f32::consts::FRAC_PI_2),
    (Vec3::new(-0.02, FLOOR, -0.25), std::f32::consts::FRAC_PI_2),
    (Vec3::new(0.02, FLOOR, 0.2), -std::f32::consts::FRAC_PI_2),
    (Vec3::new(-0.02, FLOOR, 0.6), std::f32::consts::FRAC_PI_2),
];
/// The one behind the wheel.
pub const WHEEL: usize = 0;

/// Its turning circle at the rear axle, and how far it backs off the road, m.
const TURN: f32 = 5.0;
const BACK: [f32; 2] = [4.5, 1.2];
/// Points of its line are this far apart, m.
const GRAIN: f32 = 0.5;
const CRUISE: f32 = 8.6;
const TOWING: f32 = 4.2;
const REVERSE: f32 = 1.7;
const PULL_AWAY: f32 = 1.3;
const BRAKES: f32 = 3.4;
/// Which side of the road it keeps to, and how far over it will go to get
/// round something: at once, and after waiting a while.
const LANE: f32 = 0.45;
const WIDE: [f32; 2] = [1.75, 3.2];
const PATIENCE: f32 = 5.0;
/// How far ahead the driver looks for something in the road, m.
const AHEAD: f32 = 24.0;
/// How far off the line a rover can be and still be at the roadside, m.
const ROADSIDE: f32 = 9.0;
/// How far off its driver makes out that a rover there wants something, m.
const SIGHT: f32 = 50.0;
/// Seconds between gears.
const SHIFT: f32 = 0.7;
/// Slack rope from its hitch to a rover, m, and what pulls when it is not.
pub const ROPE: f32 = 2.8;
const ROPE_STIFF: f32 = 700.0;
const ROPE_DAMP: f32 = 150.0;
const ROPE_MOST: f32 = 420.0;
/// A driver holding the rover's brake on this long wants to be let go, s.
const LET_GO: f32 = 0.5;

/// Which way round it goes between two spots, if both are near a stop.
pub fn between(from: Vec2, to: Vec2) -> Option<usize> {
    let near = |p: Vec2| (0..2).find(|&s| p.distance(stop(s)) < NEAR);
    let (a, b) = (near(from)?, near(to)?);
    (a != b).then_some(a)
}

/// The next time it leaves a stop at or after `minute`: minutes from then.
pub fn wait(stop: usize, minute: f32) -> f32 {
    LEAVES[stop].iter().map(|at| (at - minute).rem_euclid(1440.0)).fold(f32::MAX, f32::min)
}

/// Somebody at `from` with `on_foot(metres)` minutes of walking in them:
/// how long until they would be on the truck and away, and how long until
/// they would be at `to` with it.
pub fn catch(minute: f32, from: Vec2, to: Vec2, on_foot: impl Fn(f32) -> f32) -> Option<(f32, f32)> {
    let leg = between(from, to)?;
    let walk = on_foot(from.distance(stop(leg)));
    let goes = walk + 2.0;
    let goes = goes + wait(leg, minute + goes);
    Some((goes, goes + RIDE + on_foot(stop(1 - leg).distance(to))))
}

/// The end of the slip's own line, inland of the water.
fn slip(back: f32, side: f32) -> Vec2 {
    let axis = (SLIP_EAST - SLIP_WEST).normalize();
    SLIP_WEST - axis * back + Vec2::new(-axis.y, axis.x) * side
}

/// Where on the road it stops to back into each stop, and which way it is
/// going when it gets there.
fn corner(stop: usize) -> (Vec2, Vec2) {
    match stop {
        YARD => (Vec2::new(2587.3, 2400.1), Vec2::NEG_X),
        _ => (slip(65.0, 0.0), (SLIP_EAST - SLIP_WEST).normalize()),
    }
}

/// Where its rear axle rests at a stop, and which way it is then facing.
fn berth(stop: usize) -> (Vec2, Vec2) {
    let (at, way) = corner(stop);
    let right = Vec2::new(-way.y, way.x);
    (at - way * TURN + right * (TURN + BACK[stop]), -right)
}

pub fn stop(stop: usize) -> Vec2 {
    berth(stop).0
}

/// A spot beside it as it stands at a stop, in its own frame, facing it.
pub fn beside(at: usize, x: f32, z: f32) -> (Vec2, f32) {
    let (rear, nose) = berth(at);
    let right = Vec2::new(-nose.y, nose.x);
    (rear + right * x - nose * z, heading_to(-right * x.signum()))
}

/// Where the `k`th person waiting for it stands, and the way they face: a
/// loose row off its left flank, out of its way in and out.
pub fn queue(at: usize, k: usize) -> (Vec2, f32) {
    let (rear, nose) = berth(at);
    let left = Vec2::new(nose.y, -nose.x);
    let spot = rear + left * (HALF_WIDTH + 1.5 + 0.95 * (k / 4) as f32) + nose * (0.95 * (k % 4) as f32 - 1.6);
    (spot, heading_to(-left))
}

#[derive(Clone, Copy, Debug)]
struct Mark {
    at: Vec2,
    /// The way it faces here, whichever way it is moving.
    nose: Vec2,
    back: bool,
    /// As fast as it takes this bit, m/s, with the brakes it has.
    limit: f32,
    /// Seconds from the start.
    t: f32,
}

/// Its line from one stop to the other, out of one berth and into the next.
#[derive(Clone, Debug)]
pub struct Line {
    marks: Vec<Mark>,
}

impl Line {
    fn lay(world: &World, from: usize) -> Line {
        let to = 1 - from;
        let mut marks: Vec<(Vec2, Vec2, bool)> = Vec::new();
        // Out of the berth and round onto the road.
        let (rest, nose) = berth(from);
        let steps = (BACK[from] / GRAIN).round() as usize;
        marks.extend((0..steps).map(|k| (rest + nose * (BACK[from] * k as f32 / steps as f32), nose, false)));
        let (at, way) = corner(from);
        let right = Vec2::new(-way.y, way.x);
        let quarter = (TURN * std::f32::consts::FRAC_PI_2 / GRAIN).round() as usize;
        let hub = at - way * 2.0 * TURN + right * TURN;
        for k in 0..quarter {
            let (sin, cos) = (std::f32::consts::FRAC_PI_2 * k as f32 / quarter as f32).sin_cos();
            marks.push((hub + way * TURN * cos - right * TURN * sin, -right * cos - way * sin, false));
        }
        // Along the road, with the corners taken off.
        let (start, (end, into)) = (at - way * 2.0 * TURN, corner(to));
        let road = even(&world.route(start, end), start, end);
        let n = road.len();
        for k in 0..n {
            let eased = |k: usize| {
                let r = 5.min(k).min(n - 1 - k);
                road[k - r..=k + r].iter().sum::<Vec2>() / (2 * r + 1) as f32
            };
            let ahead = if k + 1 < n { eased(k + 1) - eased(k.saturating_sub(1)) } else { into };
            marks.push((eased(k), ahead.normalize_or(into), false));
        }
        // Past the berth, and back into it.
        let right = Vec2::new(-into.y, into.x);
        for k in 0..=quarter {
            let (sin, cos) = (std::f32::consts::FRAC_PI_2 * k as f32 / quarter as f32).sin_cos();
            marks.push((end - into * TURN * sin + right * TURN * (1.0 - cos), into * cos - right * sin, true));
        }
        let steps = (BACK[to] / GRAIN).round() as usize;
        let (rest, nose) = berth(to);
        marks.extend((1..=steps).map(|k| (rest + nose * BACK[to] * (1.0 - k as f32 / steps as f32), nose, true)));
        // How fast each bit can be taken, with room to brake for the next.
        let n = marks.len();
        let mut all: Vec<Mark> = (0..n)
            .map(|k| {
                let (at, nose, back) = marks[k];
                let (a, b) = (marks[k.saturating_sub(3)], marks[(k + 3).min(n - 1)]);
                let bend = a.1.angle_to(b.1).abs() / (GRAIN * 6.0);
                let limit = if back { REVERSE } else { (1.7 / bend.max(1e-3)).sqrt().min(CRUISE) };
                Mark { at, nose, back, limit, t: 0.0 }
            })
            .collect();
        for k in (0..n - 1).rev() {
            let next = if all[k].back != all[k + 1].back { 0.2 } else { all[k + 1].limit };
            all[k].limit = all[k].limit.min((next * next + 2.0 * 0.45 * BRAKES * GRAIN).sqrt());
        }
        let mut v = 0.4f32;
        for k in 1..n {
            v = (v * v + 2.0 * PULL_AWAY * GRAIN).sqrt().min(all[k].limit).max(0.2);
            let shift = if all[k].back != all[k - 1].back { SHIFT } else { 0.0 };
            all[k].t = all[k - 1].t + shift + all[k].at.distance(all[k - 1].at) / v;
        }
        Line { marks: all }
    }

    pub fn length(&self) -> f32 {
        (self.marks.len() - 1) as f32 * GRAIN
    }

    /// Island minutes from one end to the other.
    pub fn minutes(&self) -> f32 {
        self.marks[self.marks.len() - 1].t * TIME_RATE as f32 / 60.0
    }

    /// How far along it is some minutes after setting out.
    fn after(&self, minutes: f32) -> f32 {
        let t = minutes * 60.0 / TIME_RATE as f32;
        self.marks.partition_point(|m| m.t < t).min(self.marks.len() - 1) as f32 * GRAIN
    }

    fn index(&self, along: f32) -> usize {
        ((along / GRAIN) as usize).min(self.marks.len() - 1)
    }

    fn at(&self, along: f32) -> (Vec2, Vec2) {
        let k = self.index(along).min(self.marks.len() - 2);
        let t = (along / GRAIN - k as f32).clamp(0.0, 1.0);
        let (a, b) = (&self.marks[k], &self.marks[k + 1]);
        (a.at.lerp(b.at, t), a.nose.lerp(b.nose, t).normalize_or(a.nose))
    }

    /// How far on from here something is, and how far to the right of the
    /// line, looking as far as `reach` along the bit in this gear.
    fn find(&self, p: Vec2, from: f32, reach: f32) -> Option<(f32, f32)> {
        let first = self.index(from);
        let back = self.marks[first].back;
        let last = (first + (reach / GRAIN) as usize).min(self.marks.len() - 1);
        let near = (first..=last).take_while(|&k| self.marks[k].back == back).min_by(|&a, &b| self.marks[a].at.distance_squared(p).total_cmp(&self.marks[b].at.distance_squared(p)))?;
        let m = &self.marks[near];
        let to = p - m.at;
        let on = if back { -m.nose } else { m.nose };
        Some((near as f32 * GRAIN - from + to.dot(on), to.dot(Vec2::new(-m.nose.y, m.nose.x))))
    }

    /// How far on until it next stops to change gear, or for good.
    fn to_stop(&self, from: f32) -> f32 {
        let first = self.index(from);
        let back = self.marks[first].back;
        (first..self.marks.len()).take_while(|&k| self.marks[k].back == back).count() as f32 * GRAIN
    }
}

/// A way in points as they come, as points one grain apart.
fn even(way: &[Vec2], start: Vec2, end: Vec2) -> Vec<Vec2> {
    let mut through = vec![start];
    through.extend(way.iter().copied().filter(|p| p.distance(start) > 3.0 && p.distance(end) > 3.0));
    through.push(end);
    let total: f32 = through.windows(2).map(|w| w[0].distance(w[1])).sum();
    let n = (total / GRAIN).round().max(2.0) as usize;
    let mut out = Vec::with_capacity(n);
    let (mut k, mut gone) = (0, 0.0);
    for i in 0..n {
        let want = total * i as f32 / (n - 1) as f32;
        while k + 2 < through.len() && gone + through[k].distance(through[k + 1]) < want {
            gone += through[k].distance(through[k + 1]);
            k += 1;
        }
        let leg = through[k].distance(through[k + 1]).max(1e-3);
        out.push(through[k].lerp(through[k + 1], ((want - gone) / leg).clamp(0.0, 1.0)));
    }
    out
}

/// Why it has pulled up out on the road.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pause {
    /// A rover wants something: seconds since it stopped for it.
    Rover(f32),
}

/// The rope from its hitch to one end of the player's rover.
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct Rope {
    /// The rover's nose is on it, and not its tail.
    pub nose: bool,
    /// What it is pulling with, N.
    #[serde(skip)]
    pub tension: f32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    /// Standing at a stop, or on the way from it and how far.
    pub from: usize,
    pub along: Option<f32>,
    pub aside: f32,
    pub since: f64,
    pub met: bool,
    pub rope: Option<Rope>,
    pub hooked: Option<[f32; 3]>,
    /// Who is in it, by name, and in which seat.
    pub riders: Vec<(String, usize)>,
}

pub struct Truck {
    lines: Arc<[Line; 2]>,
    /// The stop it is at, or has come from.
    pub from: usize,
    /// How far along its line it is, if it is on the way.
    pub along: Option<f32>,
    /// The island time it came to rest at a stop.
    since: f64,
    /// Right of its line, m, and how fast that is changing.
    pub aside: f32,
    drift: f32,
    /// Along its line, m/s.
    pub speed: f32,
    accel: f32,
    /// The middle of its rear axle, on the ground.
    pub pos: Vec3,
    pub rot: Quat,
    pub vel: Vec3,
    pub ang: Vec3,
    pub heading: f32,
    /// Of the front wheels, radians, right positive; and how far the wheels have turned.
    pub steer: f32,
    pub roll: f32,
    /// How high the ground is under each wheel: front left, front right, rear left, rear right.
    pub under: [f32; 4],
    /// Its body on its springs: height, pitch and roll, and their rates.
    body: Vec3,
    rate: Vec3,
    pub braking: bool,
    pub backing: bool,
    shift: f32,
    /// Seconds stopped behind something, and what the driver last settled on.
    held_up: f32,
    want: (f32, f32),
    look: f32,
    pub pause: Option<Pause>,
    /// Somebody has got down to see to the rover, and has finished.
    pub seen_to: bool,
    /// Seconds before it would stop for the same rover again.
    leave_be: f32,
    hail: bool,
    pub flashing: f32,
    pub rope: Option<Rope>,
    braked: f32,
    /// Where the rover's winch hook has hold of it, in its own frame.
    pub hooked: Option<Vec3>,
    pub met: bool,
    /// Who is in each seat.
    pub seats: [Option<usize>; SEATS.len()],
    names: [&'static str; SEATS.len()],
    pub(crate) waiting: Vec<(String, usize)>,
    clock: f64,
}

impl Truck {
    /// Wherever the timetable has it. No truck on an island without its road.
    pub fn new(world: &World, clock: f64) -> Option<Truck> {
        if world.places.is_empty() || !world.roads.iter().any(|r| r.name == "Narrows Road") {
            return None;
        }
        let lines = Arc::new([Line::lay(world, YARD), Line::lay(world, SLIP)]);
        let mut truck = Truck {
            lines,
            from: YARD,
            along: None,
            since: 0.0,
            aside: 0.0,
            drift: 0.0,
            speed: 0.0,
            accel: 0.0,
            pos: Vec3::ZERO,
            rot: Quat::IDENTITY,
            vel: Vec3::ZERO,
            ang: Vec3::ZERO,
            heading: 0.0,
            steer: 0.0,
            roll: 0.0,
            under: [0.0; 4],
            body: Vec3::ZERO,
            rate: Vec3::ZERO,
            braking: false,
            backing: false,
            shift: 0.0,
            held_up: 0.0,
            want: (0.0, 0.0),
            look: 0.0,
            pause: None,
            seen_to: false,
            leave_be: 0.0,
            hail: false,
            flashing: 0.0,
            rope: None,
            braked: 0.0,
            hooked: None,
            met: false,
            seats: [None; SEATS.len()],
            names: [""; SEATS.len()],
            waiting: Vec::new(),
            clock,
        };
        truck.keep_time(world, clock);
        Some(truck)
    }

    /// Put it where it would be by now if nothing had held it up.
    pub fn keep_time(&mut self, world: &World, clock: f64) {
        let minute = (clock.rem_euclid(DAY) / 60.0) as f32;
        // Whichever departure was the last.
        let ago = |s: usize| LEAVES[s].iter().map(|at| (minute - at).rem_euclid(1440.0)).fold(f32::MAX, f32::min);
        let from = if ago(YARD) < ago(SLIP) { YARD } else { SLIP };
        let gone = ago(from);
        let line = &self.lines[from];
        if gone < line.minutes() {
            (self.from, self.along) = (from, Some(line.after(gone)));
            self.speed = line.marks[line.index(line.after(gone))].limit * 0.8;
        } else {
            (self.from, self.along, self.speed) = (1 - from, None, 0.0);
            self.since = clock - (gone - line.minutes()) as f64 * 60.0;
        }
        self.aside = 0.0;
        self.drift = 0.0;
        self.pause = None;
        self.rope = None;
        self.hooked = None;
        self.held_up = 0.0;
        self.want = (self.aside, CRUISE);
        self.stand(world);
    }

    pub(crate) fn take(&mut self, seat: usize, who: usize, name: &'static str) {
        self.seats[seat] = Some(who);
        self.names[seat] = name;
    }

    pub fn save(&self) -> Saved {
        let mut riders: Vec<(String, usize)> = (0..SEATS.len()).filter(|&s| self.seats[s].is_some()).map(|s| (self.names[s].to_string(), s)).collect();
        riders.extend(self.waiting.iter().cloned());
        Saved { from: self.from, along: self.along, aside: self.aside, since: self.since, met: self.met, rope: self.rope, hooked: self.hooked.map(|p| p.to_array()), riders }
    }

    pub fn restore(&mut self, world: &World, clock: f64, s: Saved) {
        if s.from > 1 || !s.aside.is_finite() || s.along.is_some_and(|a| !a.is_finite()) {
            return;
        }
        self.from = s.from;
        self.along = s.along.map(|a| a.clamp(0.0, self.lines[s.from].length()));
        self.aside = s.aside.clamp(-WIDE[1], WIDE[1]);
        self.since = s.since;
        self.met = s.met;
        self.rope = s.rope;
        self.hooked = s.hooked.map(Vec3::from).filter(|p| p.is_finite());
        self.waiting = s.riders.into_iter().filter(|(_, seat)| *seat < SEATS.len()).collect();
        self.speed = 0.0;
        self.clock = clock;
        self.stand(world);
    }

    /// The stop it is standing at, if it is at one.
    pub fn stopped_at(&self) -> Option<usize> {
        self.along.is_none().then_some(self.from)
    }

    /// Where it is going, or goes next.
    pub fn bound(&self) -> usize {
        1 - self.from
    }

    /// A spot this far on along its line and this far to the right of it,
    /// and the way it will be going there.
    pub fn up_the_road(&self, on: f32, right: f32) -> Option<(Vec2, Vec2)> {
        let (at, nose) = self.lines[self.from].at(self.along? + on);
        Some((at + Vec2::new(-nose.y, nose.x) * right, nose))
    }

    /// Island minutes until it is due to go from the stop it is at: under
    /// nothing if it is late.
    pub fn due(&self, clock: f64) -> Option<f32> {
        let at = self.stopped_at()?;
        let came = (self.since.rem_euclid(DAY) / 60.0) as f32;
        Some(wait(at, came) - ((clock - self.since) / 60.0) as f32)
    }

    /// Can somebody get in for the next run?
    pub fn open(&self, clock: f64) -> bool {
        self.due(clock).is_some_and(|d| d < OPEN)
    }

    /// How far to the right the driver means to be, m, and how fast to go, m/s.
    pub fn wants(&self) -> (f32, f32) {
        self.want
    }

    /// Standing on the road for somebody to get down.
    pub fn helping(&self) -> bool {
        self.pause.is_some() && self.speed.abs() < 0.05
    }

    pub fn to_world(&self, local: Vec3) -> Vec3 {
        self.pos + self.rot * local
    }

    pub fn local(&self, p: Vec3) -> Vec3 {
        self.rot.inverse() * (p - self.pos)
    }

    pub fn point_vel(&self, p: Vec3) -> Vec3 {
        self.vel + self.ang.cross(p - self.pos)
    }

    /// Where somebody's feet are in a seat, and which way they face.
    pub fn seat(&self, k: usize) -> (Vec3, f32) {
        let (at, face) = SEATS[k];
        (self.to_world(at), self.heading + face)
    }

    /// The step up to a seat, from the ground: by a cab door or off the tail.
    pub fn step_of(&self, k: usize) -> Vec2 {
        let x = match k {
            0 => Vec3::new(-HALF_WIDTH - 0.5, 0.0, -2.3),
            1 => Vec3::new(HALF_WIDTH + 0.5, 0.0, -2.3),
            _ => Vec3::new(0.0, 0.0, TAIL + 0.55),
        };
        self.to_world(x).xz()
    }

    /// The headlamps are on at the wheel when it is dark, or blinked.
    pub fn lamps(&self, dark: bool) -> bool {
        let manned = self.seats[WHEEL].is_some();
        let blink = self.flashing > 0.0 && (self.flashing * 4.0).fract() < 0.5;
        manned && (dark != blink)
    }

    /// What of it is solid: chassis and bed, the cab, the sides and tailgate.
    pub fn solids(&self) -> [Solid; 5] {
        let block = |x: (f32, f32), y: (f32, f32), z: (f32, f32)| {
            let mid = Vec3::new(x.0 + x.1, y.0 + y.1, z.0 + z.1) * 0.5;
            Solid { centre: self.to_world(mid), rot: self.rot, half: Vec3::new(x.1 - x.0, y.1 - y.0, z.1 - z.0) * 0.5, rail: None }
        };
        let w = HALF_WIDTH;
        [
            block((-w, w), (0.2, FLOOR), (-NOSE, TAIL)),
            block((-w, w), (FLOOR, CAB_TOP), CAB),
            block((-w, -w + 0.06), (FLOOR, SIDES), (CAB.1, TAIL)),
            block((w - 0.06, w), (FLOOR, SIDES), (CAB.1, TAIL)),
            block((-w, w), (FLOOR, SIDES), (TAIL - 0.06, TAIL)),
        ]
    }

    /// Is there anything of it at this point, give or take?
    pub fn covers(&self, p: Vec3, give: f32) -> bool {
        self.solids().iter().any(|s| s.hit(p, give, p).is_some())
    }

    fn pose(&self) -> (Vec2, Vec2) {
        let (at, nose) = match self.along {
            Some(along) => self.lines[self.from].at(along),
            None => berth(self.from),
        };
        (at + Vec2::new(-nose.y, nose.x) * self.aside, nose)
    }

    /// Set it down on its wheels here with its springs still.
    fn stand(&mut self, world: &World) {
        let (at, nose) = self.pose();
        self.heading = heading_to(nose);
        self.feel(world, at);
        self.body = self.level();
        self.rate = Vec3::ZERO;
        self.vel = Vec3::ZERO;
        self.ang = Vec3::ZERO;
        self.set(at);
    }

    /// The ground under each wheel.
    fn feel(&mut self, world: &World, at: Vec2) {
        let nose = Vec2::new(self.heading.sin(), -self.heading.cos());
        let right = Vec2::new(-nose.y, nose.x);
        for (k, under) in self.under.iter_mut().enumerate() {
            let p = at + nose * if k < 2 { WHEELBASE } else { 0.0 } + right * if k % 2 == 0 { -TRACK } else { TRACK };
            *under = world.height(p.x, p.y);
        }
    }

    /// How the wheels alone would have the body: height at the rear axle, nose up, right side down.
    fn level(&self) -> Vec3 {
        let [fl, fr, rl, rr] = self.under;
        Vec3::new((rl + rr) * 0.5, ((fl + fr - rl - rr) * 0.5 / WHEELBASE).atan(), ((fl + rl - fr - rr) * 0.25 / TRACK).atan())
    }

    fn set(&mut self, at: Vec2) {
        self.pos = Vec3::new(at.x, self.body.x, at.y);
        self.rot = Quat::from_rotation_y(-self.heading) * Quat::from_rotation_x(self.body.y) * Quat::from_rotation_z(-self.body.z);
    }

    /// Move it on by `dt`, towards the speed and side the driver wants.
    fn drive(&mut self, world: &World, dt: f32) {
        let was = (self.pos, self.heading);
        if let Some(along) = self.along {
            let line = self.lines.clone();
            let line = &line[self.from];
            let k = line.index(along);
            let m = line.marks[k];
            if m.back != self.backing {
                self.speed = 0.0;
                self.backing = m.back;
                self.shift = SHIFT;
            }
            self.shift = (self.shift - dt).max(0.0);
            let want = if self.shift > 0.0 { 0.0 } else { self.want.1.min(m.limit) };
            let accel = ((want - self.speed) * 3.0).clamp(-BRAKES, PULL_AWAY);
            self.speed = (self.speed + accel * dt).max(0.0);
            self.accel += (accel - self.accel) * (1.0 - (-10.0 * dt).exp());
            self.braking = want + 0.15 < self.speed || self.speed < 0.05;
            // Over to one side only as fast as it is going along.
            let most = 0.28 * self.speed;
            let over = ((self.want.0 - self.aside) * 1.6).clamp(-most, most);
            self.drift += (over - self.drift) * (1.0 - (-5.0 * dt).exp());
            self.drift = self.drift.clamp(-most, most);
            self.aside += self.drift * dt;
            let along = along + self.speed * dt;
            self.along = Some(along.min(line.length()));
        } else {
            (self.speed, self.accel, self.drift, self.braking) = (0.0, 0.0, 0.0, false);
        }
        let (at, nose) = self.pose();
        let way = if self.backing { -1.0 } else { 1.0 };
        let heading = heading_to(nose) + (way * self.drift).atan2(self.speed.max(0.6));
        let swing = wrap(heading - self.heading);
        self.heading = wrap(self.heading + swing * (1.0 - (-12.0 * dt).exp()));
        let turning = wrap(self.heading - was.1) / dt;
        let steer = (turning * WHEELBASE * way).atan2(self.speed.max(0.4)).clamp(-0.62, 0.62);
        self.steer += (steer - self.steer) * (1.0 - (-7.0 * dt).exp());
        self.roll += way * self.speed * dt / WHEEL_RADIUS;
        if self.speed > 0.01 || self.rate.length_squared() > 1e-7 {
            self.feel(world, at);
        }
        // Squat, dive and lean on the springs, on top of the lie of the road.
        let lean = Vec3::new(0.0, 0.014 * way * self.accel, -0.013 * turning * self.speed * way);
        let off = self.level() + lean - self.body;
        self.rate += (off * Vec3::new(130.0, 95.0, 80.0) - self.rate * Vec3::new(9.0, 6.5, 5.5)) * dt;
        self.body += self.rate * dt;
        // The springs only have so much in them.
        self.body.x = self.body.x.clamp(self.level().x - 0.12, self.level().x + 0.12);
        self.set(at);
        self.vel = (self.pos - was.0) / dt;
        self.ang = Vec3::new(0.0, -turning, 0.0);
    }

    /// The far end of the rope, on the rover.
    pub fn eye(rover: &Rover, nose: bool) -> Vec3 {
        let end = if nose { crate::kit::End::Nose } else { crate::kit::End::Tail };
        rover.pos + rover.rot * Vec3::new(0.0, rover.spec.wheels[0].attach.y, rover.spec.end(end))
    }

    /// Which end of the rover is nearer the hitch.
    pub fn nearer_end(&self, rover: &Rover) -> bool {
        let hitch = self.to_world(HITCH);
        Self::eye(rover, true).distance(hitch) <= Self::eye(rover, false).distance(hitch)
    }

    /// The way its wheels should let it roll on the rope: forwards or back.
    pub fn hauls(&self) -> Option<f32> {
        self.rope.map(|r| if r.nose { 1.0 } else { -1.0 })
    }

    /// It cannot get itself along: over, drowned, flat or going nowhere.
    pub fn in_trouble(rover: &Rover, bogged: f32) -> bool {
        rover.tipped() || rover.flooded || rover.battery_wh <= 0.0 || bogged > people::BOGGED
    }
}

fn wrap(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

/// Something that might be in the road: where, how far round, how fast.
struct Thing {
    at: Vec2,
    girth: f32,
    vel: Vec2,
}

impl Game {
    /// The truck's day, `dt` seconds of it. The game goes by its own steps;
    /// something that only wants people where they would be can take longer ones.
    pub fn step_truck(&mut self, input: &Controls, dt: f32) {
        let Some(mut truck) = self.truck.take() else { return };
        // Somebody moved the clock: it is wherever it would be by now.
        if (self.clock - truck.clock).abs() > 120.0 {
            truck.keep_time(&self.world, self.clock);
        }
        truck.clock = self.clock;
        self.truck_looks(&mut truck, dt);
        self.truck_goes(&mut truck);
        truck.drive(&self.world, dt);
        self.truck_meets(&mut truck);
        self.truck_tows(&mut truck, input, dt);
        let start = self.events.len();
        people::lift::step(&mut self.people, &mut truck, &self.world, &mut self.rover, self.bogged, self.clock, dt, &mut self.events);
        if self.events[start..].iter().any(|e| matches!(e, Event::Truck(TruckEvent::Roped(_)))) {
            self.face.glad = 2.5;
        }
        if !truck.met && truck.pos.distance(self.rover.pos) < 14.0 {
            truck.met = true;
            self.events.push(Event::Truck(TruckEvent::Met));
        }
        self.truck = Some(truck);
    }

    /// Setting off, and arriving.
    fn truck_goes(&mut self, truck: &mut Truck) {
        match truck.along {
            None => {
                let ready = truck.seats[WHEEL].is_some() && !self.people.iter().any(|p| p.climbing());
                if ready && truck.due(self.clock).is_some_and(|d| d <= 0.0) {
                    truck.along = Some(0.0);
                    truck.backing = false;
                    truck.shift = 0.0;
                    truck.leave_be = 0.0;
                }
            }
            Some(along) if along >= truck.lines[truck.from].length() - 0.05 => {
                truck.from = 1 - truck.from;
                truck.along = None;
                truck.since = self.clock;
                truck.aside = 0.0;
                truck.held_up = 0.0;
            }
            Some(_) => {}
        }
    }

    /// What is in the road, and what to do about it. The driver looks
    /// thirty times a second, which is more than most do.
    fn truck_looks(&mut self, truck: &mut Truck, dt: f32) {
        truck.flashing = (truck.flashing - dt).max(0.0);
        truck.leave_be = (truck.leave_be - dt).max(0.0);
        if let Some(Pause::Rover(t)) = &mut truck.pause {
            *t += dt;
        }
        let Some(along) = truck.along else {
            truck.pause = None;
            return;
        };
        truck.look -= dt;
        if truck.look > 0.0 {
            return;
        }
        let beat = dt.max(STEP * 8.0);
        truck.look = beat;
        self.truck_hailed(truck, along);
        let lines = truck.lines.clone();
        let line = &lines[truck.from];
        let backing = line.marks[line.index(along)].back;
        let near = |p: Vec3| p.distance_squared(truck.pos) < (AHEAD + 6.0) * (AHEAD + 6.0);
        let mut things: Vec<Thing> = Vec::new();
        let r = &self.rover;
        if near(r.pos) && truck.rope.is_none() {
            things.push(Thing { at: r.pos.xz(), girth: 0.45, vel: r.vel.xz() });
        }
        things.extend(self.bot.iter().filter(|b| near(b.rover.pos)).map(|b| Thing { at: b.rover.pos.xz(), girth: 0.45, vel: b.rover.vel.xz() }));
        things.extend(self.people.iter().filter(|p| p.outdoors() && !p.in_truck() && near(p.pos)).map(|p| Thing { at: p.at(), girth: 0.35, vel: p.forward().xz() * p.speed }));
        things.extend(self.flock.iter().flat_map(|f| &f.sheep).filter(|s| near(s.pos)).map(|s| Thing { at: s.pos.xz(), girth: 0.45, vel: Vec2::ZERO }));
        things.extend(self.items.iter().filter(|i| !i.carried && i.mass > 1.5 && near(i.pos) && truck.local(i.pos).y < 0.6).map(|i| Thing { at: i.pos.xz(), girth: i.half.x.max(i.half.z), vel: Vec2::ZERO }));
        let front = if backing { TAIL } else { NOSE };
        let reach = front + if backing { 5.0 } else { AHEAD };
        let ahead: Vec<(f32, f32, f32, f32)> = things
            .iter()
            .filter_map(|t| {
                let (on, aside) = line.find(t.at, along, reach)?;
                // Beside it or behind is somebody else's look-out.
                let way = line.at(along + on.max(0.0)).1 * if backing { -1.0 } else { 1.0 };
                (on > front - 0.3 && on < reach).then(|| (on - front - t.girth, aside, t.girth, t.vel.dot(way)))
            })
            .collect();
        // Nor does it pull back in on anything until its tail is past.
        let astern = (along - TAIL - 1.0).max(0.0);
        let beside: Vec<(f32, f32)> = things
            .iter()
            .filter_map(|t| {
                let (on, aside) = line.find(t.at, astern, along - astern + front)?;
                let on = on - (along - astern);
                (!backing && on > -TAIL - t.girth - 0.4 && on <= front - 0.3).then_some((aside, t.girth))
            })
            .collect();
        let home = if backing || line.to_stop(along) < 9.0 || along < 14.0 { 0.0 } else { LANE };
        let room = if backing { 0.0 } else { WIDE[(truck.held_up > PATIENCE) as usize] };
        let gap = |side: f32| ahead.iter().filter(|(_, aside, girth, _)| (aside - side).abs() < HALF_WIDTH + girth + 0.22).map(|a| (a.0, a.3)).min_by(|a, b| a.0.total_cmp(&b.0));
        let grounded = |side: f32| {
            (0..8).all(|k| {
                let (at, nose) = line.at(along + front + 1.0 + k as f32 * 1.6);
                let p = at + Vec2::new(-nose.y, nose.x) * side;
                let steep = (self.world.height(p.x, p.y) - self.world.height(at.x, at.y)).abs() > 0.14 + 0.2 * side.abs();
                !steep && self.world.dry(p.x, p.y) && !self.world.obstacles_near(p.x, p.y).any(|o| {
                    let q = o.to_local(Vec3::new(p.x, o.centre.y, p.y)).abs();
                    q.x < o.half.x + HALF_WIDTH + 0.1 && q.z < o.half.z + HALF_WIDTH + 0.1
                })
            })
        };
        // The side of the road it is on if that is clear, else the nearest that is.
        let mut side = home;
        if gap(home).is_some() && room > 0.0 {
            let mut others: Vec<f32> = (0..=14).map(|k| -room + room * k as f32 / 7.0).collect();
            others.sort_by(|a, b| (a - truck.aside).abs().total_cmp(&(b - truck.aside).abs()));
            side = others.into_iter().find(|&s| gap(s).is_none() && grounded(s)).unwrap_or(home);
        }
        for (aside, girth) in &beside {
            let clear = HALF_WIDTH + girth + 0.2;
            if (aside - side).abs() < clear {
                side = truck.aside;
            }
        }
        let mut speed = if beside.is_empty() { CRUISE } else { 3.8 };
        // Until it is over there it is still behind the thing.
        for s in [side, truck.aside] {
            if let Some((left, theirs)) = gap(s) {
                let clear = if s == side { 1.4 } else { 0.7 };
                speed = speed.min((2.0 * 0.5 * BRAKES * (left - clear).max(0.0)).sqrt() + theirs.max(0.0));
            }
        }
        // Easy past anybody close by.
        if ahead.iter().any(|(on, aside, ..)| *on < 9.0 && (aside - truck.aside).abs() < 2.6) {
            speed = speed.min(3.4);
        }
        if truck.rope.is_some() {
            speed = speed.min(TOWING);
        }
        let blocked = speed < 0.3 && truck.speed < 0.3 && truck.pause.is_none();
        let was = truck.held_up;
        truck.held_up = if blocked { truck.held_up + beat } else { (truck.held_up - 0.5 * beat).max(0.0) };
        if was < 2.0 && truck.held_up >= 2.0 {
            truck.flashing = 0.75;
        }
        if truck.pause.is_some() {
            speed = 0.0;
        } else if let Some((on, _)) = self.truck_wanted(truck, along) {
            // Pull up with the tail just past the rover, for the rope.
            let left = on + TAIL + 1.7;
            speed = speed.min((2.0 * 0.4 * BRAKES * left.max(0.0)).sqrt());
            if left < 0.25 || (left < 14.0 && truck.speed < 0.1 && truck.held_up > 1.0) {
                truck.pause = Some(Pause::Rover(0.0));
                truck.seen_to = false;
                speed = 0.0;
            }
        }
        // Short of the turn with a rover on the rope, it is let go first.
        if truck.rope.is_some() && !backing && line.to_stop(along) < 5.0 && truck.pause.is_none() {
            truck.pause = Some(Pause::Rover(0.0));
            truck.seen_to = false;
            speed = 0.0;
        }
        truck.want = (side, speed);
    }

    /// The rover at the roadside it means to stop for: how far on, and how far over.
    fn truck_wanted(&self, truck: &Truck, along: f32) -> Option<(f32, f32)> {
        if !truck.hail|| truck.rope.is_some() || truck.seats[WHEEL].is_none() {
            return None;
        }
        let line = &truck.lines[truck.from];
        // It may be beside the cab by now, or just behind it.
        let from = (along - 6.0).max(0.0);
        let (on, aside) = line.find(self.rover.pos.xz(), from, AHEAD + 40.0)?;
        (aside.abs() < ROADSIDE).then_some((on - (along - from), aside))
    }

    /// Has the rover asked it to stop, or does it plainly need to?
    fn truck_hailed(&mut self, truck: &mut Truck, along: f32) {
        let line = &truck.lines[truck.from];
        let backing = line.marks[line.index(along)].back;
        if truck.pause.is_some() || truck.rope.is_some() || backing || truck.seats[WHEEL].is_none() {
            return;
        }
        let r = &self.rover;
        // It drove off, or it is too late to pull up for.
        let there = line.find(r.pos.xz(), (along - 6.0).max(0.0), AHEAD + 40.0).filter(|(_, aside)| aside.abs() < ROADSIDE);
        if truck.hail && (there.is_none() || r.vel.length() > 1.5) {
            truck.hail = false;
        }
        let Some((on, _)) = there.map(|(on, aside)| (on - 6.0f32.min(along), aside)) else { return };
        let room = on > -1.0 && line.to_stop(along) > on + 14.0 && r.vel.length() < 0.6;
        if truck.hail || !room {
            return;
        }
        let eyes = truck.to_world(Vec3::new(-0.4, 1.8, -2.4));
        // A driver has their eyes on the road, and anything at the side of it
        // that waggles its wheels or its lamps is talking to them.
        let asked = self.body.showing().filter(|(g, _)| matches!(g, Gesture::Flash | Gesture::Wiggle) && r.pos.distance(eyes) < SIGHT);
        let trouble = truck.leave_be == 0.0 && on < 30.0 && Truck::in_trouble(r, self.bogged);
        if asked.is_some() || trouble {
            truck.hail = true;
            truck.flashing = 0.75;
            self.events.push(Event::Truck(TruckEvent::Stopping));
        }
    }

    /// It is solid to the rovers and to anything loose.
    fn truck_meets(&mut self, truck: &mut Truck) {
        let solids = truck.solids();
        let mut hardest = 0.0f32;
        let push = |r: &mut Rover| {
            if r.pos.distance_squared(truck.pos) > 36.0 {
                return 0.0;
            }
            let (m, mut hard) = (r.spec.mass, 0.0f32);
            for (at, &point) in cargo::rover_points(r).iter().take(cargo::WHEELS.end).enumerate() {
                for solid in &solids {
                    if let Some((p, n, depth)) = cargo::rover_contact(r, at, point, solid) {
                        let rel = r.point_vel(p) - truck.point_vel(p);
                        hard = hard.max(-rel.dot(n));
                        r.shove(p, cargo::press(m * 1500.0, m * 26.0, 0.45, depth, n, rel, m * GRAVITY * 20.0, None));
                    }
                }
            }
            hard
        };
        hardest = hardest.max(push(&mut self.rover));
        self.rover.knock = self.rover.knock.max(hardest);
        if let Some(bot) = &mut self.bot
            && push(&mut bot.rover) > 1.2
        {
            bot.wince = 1.0;
        }
        if hardest > 0.4 {
            truck.want.1 = 0.0;
        }
        let held = self.arm.held.map(|h| h.item);
        for (i, it) in self.items.iter_mut().enumerate() {
            if it.carried || held == Some(i) || it.pos.distance_squared(truck.pos) > 25.0 {
                continue;
            }
            jostle(it, truck, &solids);
        }
    }

    /// The rope to the rover, and the rover's own hook on the truck.
    fn truck_tows(&mut self, truck: &mut Truck, input: &Controls, dt: f32) {
        if let Some(rope) = truck.rope {
            let eye = Truck::eye(&self.rover, rope.nose);
            let reach = truck.to_world(HITCH) - eye;
            let long = reach.length();
            let way = reach / long.max(1e-3);
            let parting = (truck.point_vel(eye) - self.rover.point_vel(eye)).dot(way);
            let pull = if long > ROPE { ((long - ROPE) * ROPE_STIFF + parting * ROPE_DAMP).clamp(0.0, ROPE_MOST) } else { 0.0 };
            self.rover.shove(eye, way * pull);
            truck.braked = if input.handbrake { truck.braked + dt } else { 0.0 };
            // It is a slip knot: anybody who wants out of it can be.
            let gone = long > ROPE + 6.0 || (truck.braked > LET_GO && truck.pause.is_none());
            truck.rope = (!gone).then_some(Rope { tension: pull, ..rope });
            if gone {
                truck.leave_be = 90.0;
                truck.hail = false;
                self.events.push(Event::Truck(TruckEvent::LetGo));
            }
        }
        // A hook round some part of it goes where it goes.
        match (truck.hooked, self.winch.hook) {
            (Some(local), Hook::Set { fast: true, hold, .. }) => {
                self.winch.hook = Hook::Set { pos: truck.to_world(local), hold, fast: true };
            }
            (Some(_), _) => truck.hooked = None,
            (None, Hook::Flying { pos, .. } | Hook::Lying { pos, .. }) if !self.winch.let_go() && truck.covers(pos + Vec3::Y * 0.05, 0.07) => {
                truck.hooked = Some(truck.local(pos));
                self.winch.catch(pos);
                self.events.push(Event::Winch(crate::game::events::WinchEvent::Bit { fast: true }));
            }
            _ => {}
        }
    }
}

impl Truck {
    /// The driver is back in and there is nothing more to stop for.
    pub(crate) fn carry_on(&mut self) {
        self.pause = None;
        self.hail = false;
        self.leave_be = 60.0;
    }
}

fn stop_name(stop: usize) -> &'static str {
    if stop == YARD { "Saltgrass" } else { crate::island::WEST_SLIP }
}

/// What it is doing, as a neighbour would say it.
pub fn line(game: &Game) -> String {
    let Some(t) = &game.truck else { return String::new() };
    if t.rope.is_some() {
        return "a rover on the rope behind".into();
    }
    match (t.stopped_at(), t.due(game.clock)) {
        (Some(at), Some(due)) if due > 0.0 => {
            let minute = game.minute_of_day() + due;
            format!("stood at {} until {}", stop_name(at), crate::ferry::hhmm(minute.rem_euclid(1440.0)))
        }
        (Some(at), _) => format!("about to leave {}", stop_name(at)),
        _ if t.pause.is_some() => "stopped at the roadside to see to a rover".into(),
        _ => format!("on the road to {}", stop_name(t.bound())),
    }
}

/// Its hours, for anybody who wants to be at the roadside for it.
pub fn hours() -> String {
    let list = |stop: usize| {
        let all: Vec<String> = LEAVES[stop].iter().map(|&m| crate::ferry::hhmm(m)).collect();
        format!("{} and {}", all[..3].join(", "), all[3])
    };
    format!("Meets the boats: leaves Saltgrass at {}, and {} at {}.", list(YARD), crate::island::WEST_SLIP, list(SLIP))
}

/// Something loose against the truck, or riding in the bed.
fn jostle(it: &mut Item, truck: &Truck, solids: &[Solid; 5]) {
    let m = it.mass;
    for k in 0..8 {
        let p = it.corner(k);
        for solid in solids {
            if let Some((n, depth)) = solid.hit(p, 0.0, it.pos) {
                let rel = it.point_vel(p) - truck.point_vel(p);
                it.shove(p, cargo::press(m * 900.0, m * 14.0, 0.6, depth, n, rel, m * GRAVITY * 12.0, None));
            }
        }
    }
}
