//! A lift on the long roads.
//!
//! Each of the two big settlements keeps a couple of old pickups at the
//! place its far roads start from. Anyone grown who sets out from beside
//! one along a road longer than a good walk drives it instead, and leaves
//! it at the other end. Nothing is arranged beyond that. The island only
//! works out, from when the truck pulls away and where everyone on that
//! road has got to, whom it will come up behind and when.
//!
//! What happens there belongs to the two of them. The driver pulls up
//! just past anyone they have nothing against while there is room: one
//! seat in the cab for the old and the small, and the bed for as many as
//! will fit, which is more than it looks. The walker climbs over the
//! tailgate, or waves it on because the door is in sight, or because the
//! walk was the point, or because of who is driving. Whoever gets in
//! arrives when the truck does, which on the quarry road is two hours
//! sooner than their feet would have managed.
//!
//! One courtesy shapes the whole thing. At the far end of a road, someone
//! who came out from town does not take the last truck while others who
//! came out are still there: it is left for the last one down, who then
//! collects everybody who started walking.
//!
//! What must stay true:
//! - A truck is parked in one place or driven by one resident on one
//!   stretch; a rider is in at most one truck.
//! - Nobody is moved who is not, at that minute, on foot on that stretch
//!   going that way; a walker who has gone by the time the truck gets
//!   there is simply not there.
//! - A lift changes when someone arrives and nothing else about their
//!   day. The picture (`sim_preview::lifts`) draws the same truck, stops
//!   and seats from what is written here and decides nothing.
use super::*;
use crate::dialogue::Line;
use std::fmt::Write;

pub const SYSTEM: &str = "lift";
/// A stretch shorter than this is walked, metres.
const LONG: f64 = 1200.;
/// What an old pickup makes of a gravel road, metres a minute.
const SPEED: f64 = 300.;
/// Runs the island keeps for the picture.
const KEPT: usize = 24;
/// Minutes to get in and pull away, and to stop and get everyone down.
pub const START: f64 = 0.4;
pub const PARK: f64 = 0.45;
/// How long the truck stands for someone climbing in, and for a word
/// through the window with someone who is not.
const BOARD: f64 = 0.8;
const WORD: f64 = 0.3;
/// The truck pulls up this far past whoever it stops for, metres.
const PAST: f64 = 4.5;
/// Room in the bed, in half places: a child takes one, most people two,
/// and anyone with a real tail three.
const BED: u32 = 17;
/// A walk shorter than this is not worth climbing over a tailgate for.
const NEAR: f64 = 4.;
/// Where the trucks are kept, and how many.
const STANDS: [(&str, usize); 2] = [("reach-market-walk", 2), ("bay-pier-walk", 2)];

/// Why a lift did not happen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Why {
    /// Nearly there.
    Near,
    /// Out for the walk.
    Walk,
    /// Something between the two of them.
    Grudge,
    /// No room left in the back.
    Full,
}

/// What came of the truck coming up behind someone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Answer {
    Aboard,
    /// The truck stopped; the walker waved it on.
    WavedOn(Why),
    /// The driver did not stop.
    Passed(Why),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Met {
    /// The truck has not got there yet.
    #[default]
    Ahead,
    Done,
    /// The walker was no longer on the road.
    Gone,
}

/// One walker the truck comes up behind.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stop {
    pub who: Id,
    /// The minute the truck pulls up, with its fraction.
    pub at: f64,
    /// How far along the stretch the walker is then, and the truck.
    pub frac: f64,
    pub pull: f64,
    /// How long the truck stands.
    pub hold: f64,
    pub answer: Answer,
    /// When the walker set out and how long their feet would have taken.
    pub began: Minute,
    pub took: f64,
    /// 1 is the seat beside the driver, 2 and up are places in the bed.
    pub seat: u8,
    #[serde(default)]
    pub met: Met,
}

/// One drive along one stretch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Run {
    pub serial: u32,
    pub truck: usize,
    pub driver: Id,
    pub from: Id,
    pub to: Id,
    pub start: Minute,
    pub end: Minute,
    /// Minutes the truck needs for the whole stretch with nobody on it.
    pub pace: f64,
    /// Which bay it left and which it will take.
    pub bays: [u8; 2],
    pub stops: Vec<Stop>,
    #[serde(default)]
    pub planned: bool,
    #[serde(default)]
    pub settled: bool,
    #[serde(default)]
    pub event: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Truck {
    pub parked: Id,
    pub bay: u8,
    pub driver: Option<Id>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Lifts {
    #[serde(default)]
    made: bool,
    #[serde(default)]
    pub trucks: Vec<Truck>,
    #[serde(default)]
    pub recent: Vec<Run>,
    #[serde(default)]
    next: u32,
    /// Lifts given since the island began.
    #[serde(default)]
    pub given: u32,
}

impl Lifts {
    pub fn is_empty(&self) -> bool {
        !self.made
    }
}

/// What a body is doing about the truck.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// On foot, to or from it.
    Walking,
    /// Over the tailgate, or up into the cab.
    Climbing,
    Riding,
    /// Back over the tailgate.
    Down,
}

/// One instant of someone with a place in a truck.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiftPose {
    pub person: Waypoint,
    pub facing: f64,
    pub phase: Phase,
    pub phase_t: f64,
    /// 0 the driver, 1 beside the driver, 2 and up in the bed.
    pub seat: u8,
    pub truck: Waypoint,
    pub heading: f64,
}

fn lerp(a: Waypoint, b: Waypoint, t: f64) -> Waypoint {
    let t = t.clamp(0., 1.);
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
}

fn toward(from: Waypoint, to: Waypoint, otherwise: f64) -> f64 {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    if dx.hypot(dy) < 1e-6 { otherwise } else { dy.atan2(dx) }
}

fn turn(from: f64, to: f64, t: f64) -> f64 {
    let d = to - from;
    from + d.sin().atan2(d.cos()) * t.clamp(0., 1.)
}

fn first(name: &str) -> &str {
    name.split(' ').next().unwrap_or(name)
}

/// The first two into the bed stand behind the cab with their hands on
/// the roof rack; everyone after them sits on the boards.
pub fn stands(seat: u8) -> bool {
    seat == 2 || seat == 3
}

/// Where a place is in the truck: metres to the right of its middle,
/// forward of it, and above the ground (the seat for the cab, the boards
/// for whoever stands, the hips of whoever sits on them). The bed's
/// sitting places run back from the cab down both sides, then the middle.
pub fn seat_offset(seat: u8) -> [f64; 3] {
    match seat {
        0 => [-0.42, 0.95, 1.0],
        1 => [0.42, 0.95, 1.0],
        2 => [-0.44, -0.3, 0.74],
        3 => [0.44, -0.3, 0.74],
        n => {
            let k = n - 4;
            let row = f64::from(k / 2);
            let side = if k % 2 == 0 { -1. } else { 1. };
            if n < 10 {
                [side * 0.52, -0.95 - 0.5 * row, 0.78]
            } else {
                [side * 0.12, -1.2 - 0.5 * (row - 3.), 0.78]
            }
        }
    }
}

/// A point given in the truck's own frame, on the ground it stands on.
pub fn from_truck(truck: Waypoint, heading: f64, [right, forward, up]: [f64; 3]) -> Waypoint {
    let (sin, cos) = heading.sin_cos();
    [truck[0] + cos * forward + sin * right, truck[1] + sin * forward - cos * right, truck[2] + up]
}

/// Where a truck stands at a place, and the way it points.
pub fn bay(data: &Content, room: Id, slot: u8) -> (Waypoint, f64) {
    let parent = data.rooms[room].parent;
    let [x, y, z] = data.anchor(room);
    let far = parent != room && data.rooms[parent].outdoor && data.leg(room, parent).length() >= LONG;
    // At the far end of a road it stands beside the last of the road,
    // nose back the way it came; in town it stands in a row off the lane.
    if far {
        let heading = data.leg(room, parent).sample(0.002).1;
        let (sin, cos) = heading.sin_cos();
        let (along, across) = (6. + f64::from(slot) * 6.5, 4.2);
        ([x + cos * along + sin * across, y + sin * along - cos * across, z], heading)
    } else {
        let heading = data.yaw(room);
        let (sin, cos) = heading.sin_cos();
        let (along, across) = (-9. - f64::from(slot) * 3.4, 11.);
        ([x + cos * across - sin * along, y + sin * across + cos * along, z], heading + std::f64::consts::FRAC_PI_2)
    }
}

impl Run {
    /// How far along the stretch the truck is, and which stop it is
    /// standing at if it is standing.
    pub fn frac_at(&self, t: f64) -> (f64, Option<usize>) {
        let (mut t0, mut f0) = (self.start as f64 + START, 0.);
        if t <= t0 {
            return (0., None);
        }
        for (k, s) in self.stops.iter().enumerate() {
            if s.hold <= 0. {
                continue;
            }
            if t < s.at {
                return (f0 + (t - t0) / self.pace, None);
            }
            if t < s.at + s.hold {
                return (s.pull, Some(k));
            }
            (t0, f0) = (s.at + s.hold, s.pull);
        }
        ((f0 + (t - t0) / self.pace).min(1.), None)
    }

    /// The minute the truck reaches the far end.
    pub fn arrives(&self) -> f64 {
        let (mut t0, mut f0) = (self.start as f64 + START, 0.);
        for s in self.stops.iter().filter(|s| s.hold > 0.) {
            (t0, f0) = (s.at + s.hold, s.pull);
        }
        t0 + (1. - f0) * self.pace
    }

    /// Whether it is rolling at `t`.
    pub fn moving(&self, t: f64) -> bool {
        t > self.start as f64 + START && t < self.arrives() && self.frac_at(t).1.is_none()
    }

    /// Where the truck is and the way it points.
    pub fn truck(&self, data: &Content, t: f64) -> (Waypoint, f64) {
        let leg = data.leg(self.from, self.to);
        let (f, _) = self.frac_at(t);
        let (mut at, heading) = leg.sample(f);
        let leaving = f < 0.5;
        let (room, slot) = if leaving { (self.from, self.bays[0]) } else { (self.to, self.bays[1]) };
        let (stand, stand_heading) = bay(data, room, slot);
        let anchor = data.anchor(room);
        let merge = (1. - f.min(1. - f) * leg.length() / 30.).max(0.);
        let ease = merge * merge * (3. - 2. * merge);
        for k in 0..3 {
            at[k] += (stand[k] - anchor[k]) * ease;
        }
        (at, turn(heading, stand_heading, ease))
    }

    /// Everyone with a place in it, the driver first.
    pub fn aboard(&self) -> impl Iterator<Item = (Id, u8)> + '_ {
        std::iter::once((self.driver, 0))
            .chain(self.stops.iter().filter(|s| s.answer == Answer::Aboard && s.met != Met::Gone).map(|s| (s.who, s.seat)))
    }

    /// How many are in it at `t`, the driver not counted.
    pub fn riders_at(&self, t: f64) -> usize {
        self.stops.iter().filter(|s| s.answer == Answer::Aboard && s.met != Met::Gone && s.at <= t).count()
    }

    /// One of them at one instant, or `None` for anyone else.
    pub fn person(&self, data: &Content, who: Id, t: f64) -> Option<LiftPose> {
        let (truck, heading) = self.truck(data, t);
        let arrives = self.arrives();
        let pose = |person, facing, phase, phase_t, seat| LiftPose { person, facing, phase, phase_t, seat, truck, heading };
        // Beside the door for the cab, behind the tailgate for the bed.
        let ground = |seat: u8| {
            let [right, forward, _] = seat_offset(seat);
            if seat < 2 { [right * 2.6, forward, 0.] } else { [right * 0.6, -2.75, 0.] }
        };
        // Getting down at the far end and walking in.
        let down = |seat: u8| {
            let u = ((t - arrives) / (self.end as f64 - arrives).max(0.05)).clamp(0., 1.);
            let off = from_truck(truck, heading, ground(seat));
            let anchor = data.anchor(self.to);
            if u < 0.45 {
                let c = u / 0.45;
                pose(lerp(from_truck(truck, heading, seat_offset(seat)), off, c), heading, Phase::Down, c, seat)
            } else {
                let c = (u - 0.45) / 0.55;
                pose(lerp(off, anchor, c), toward(off, anchor, heading), Phase::Walking, c, seat)
            }
        };
        if who == self.driver {
            let u = (t - self.start as f64) / START;
            if u < 1. {
                let door = from_truck(truck, heading, ground(0));
                let anchor = data.anchor(self.from);
                return Some(if u < 0.6 {
                    pose(lerp(anchor, door, u / 0.6), toward(anchor, door, heading), Phase::Walking, u / 0.6, 0)
                } else {
                    let c = (u - 0.6) / 0.4;
                    pose(lerp(door, from_truck(truck, heading, seat_offset(0)), c), heading, Phase::Climbing, c, 0)
                });
            }
            if t >= arrives {
                return Some(down(0));
            }
            return Some(pose(from_truck(truck, heading, seat_offset(0)), heading, Phase::Riding, 0., 0));
        }
        let s = self.stops.iter().find(|s| s.who == who && s.answer == Answer::Aboard && s.met != Met::Gone)?;
        let leg = data.leg(self.from, self.to);
        if t < s.at {
            let (p, h) = leg.sample(((t - s.began as f64) / s.took).clamp(0., 1.));
            return Some(pose(p, h, Phase::Walking, 0., s.seat));
        }
        if t < s.at + s.hold {
            let u = (t - s.at) / s.hold;
            let (was, _) = leg.sample(s.frac);
            let foot = from_truck(truck, heading, ground(s.seat));
            return Some(if u < 0.55 {
                pose(lerp(was, foot, u / 0.55), toward(was, foot, heading), Phase::Walking, u / 0.55, s.seat)
            } else {
                let c = (u - 0.55) / 0.45;
                pose(lerp(foot, from_truck(truck, heading, seat_offset(s.seat)), c), heading, Phase::Climbing, c, s.seat)
            });
        }
        if t >= arrives {
            return Some(down(s.seat));
        }
        // The cab faces the road; the bed sits with its back to the side.
        let facing = match s.seat {
            1 => heading,
            n if stands(n) => heading,
            n if n >= 10 => heading + std::f64::consts::PI,
            n if n % 2 == 0 => heading - std::f64::consts::FRAC_PI_2,
            _ => heading + std::f64::consts::FRAC_PI_2,
        };
        Some(pose(from_truck(truck, heading, seat_offset(s.seat)), facing, Phase::Riding, 0., s.seat))
    }
}

/// The run that has a place for `who` at `t`, and their pose in it.
pub fn pose_in<'a>(runs: &'a [Run], data: &Content, who: Id, t: f64) -> Option<(&'a Run, LiftPose)> {
    runs.iter()
        .rev()
        .filter(|r| r.planned && t >= r.start as f64 && t <= r.end as f64 + 0.01)
        .find_map(|r| r.person(data, who, t).map(|p| (r, p)))
}

impl Sim {
    pub fn trucks(&self) -> &[Truck] {
        &self.s.lifts.trucks
    }

    /// The drives the island still remembers, oldest first.
    pub fn lift_runs(&self) -> &[Run] {
        &self.s.lifts.recent
    }

    pub fn lifts_given(&self) -> u32 {
        self.s.lifts.given
    }

    fn truck_of(&self, i: Id) -> Option<usize> {
        self.s.lifts.trucks.iter().position(|t| t.driver == Some(i))
    }

    /// Driving a truck, or in one: not somebody walking the road.
    pub(crate) fn in_truck(&self, i: Id) -> bool {
        if self.s.lifts.recent.is_empty() {
            return false;
        }
        let a = self.get(i);
        if a.act != Travel {
            return false;
        }
        self.truck_of(i).is_some()
            || self.s.lifts.recent.iter().any(|r| {
                !r.settled
                    && r.from == a.room
                    && r.to == a.target
                    && r.stops.iter().any(|s| s.who == i && s.answer == Answer::Aboard && s.met == Met::Done && s.began == a.start)
            })
    }

    /// Where someone with a place in a truck is this minute.
    pub(crate) fn lift_position(&self, i: Id) -> Option<(Waypoint, f64)> {
        let a = self.get(i);
        if a.act != Travel || self.s.lifts.recent.is_empty() {
            return None;
        }
        let t = self.s.clock.now as f64;
        self.s
            .lifts
            .recent
            .iter()
            .rev()
            .filter(|r| !r.settled && r.planned && r.from == a.room && r.to == a.target)
            .find_map(|r| {
                let mine = r.driver == i && r.start == a.start
                    || r.stops.iter().any(|s| s.who == i && s.began == a.start && s.answer == Answer::Aboard && s.met != Met::Gone);
                mine.then(|| r.person(&self.s.data, i, t)).flatten()
            })
            .map(|p| (p.person, p.facing))
    }

    /// A stretch a truck is worth taking along, and its length.
    fn truck_road(&self, here: Id, next: Id) -> Option<f64> {
        let d = &self.s.data;
        let open = |r: Id| {
            let room = &d.rooms[r];
            room.outdoor && !room.private && !matches!(room.portal, Portal::Sea | Portal::Ferry | Portal::Stairs)
        };
        if !d.adjacent(here, next) || !open(here) || !open(next) || d.ferry_between(here, next).is_some() || d.ferry_bypass_leg(here, next).is_some() {
            return None;
        }
        let metres = d.leg(here, next).length();
        (metres >= LONG).then_some(metres)
    }

    fn under(&self, mut room: Id, top: Id) -> bool {
        let d = &self.s.data;
        loop {
            if room == top {
                return true;
            }
            let parent = d.rooms[room].parent;
            if parent == room {
                return false;
            }
            room = parent;
        }
    }

    /// The truck `i` would drive from `here` to `next`, and the minutes
    /// it is expected to take.
    pub(super) fn choose_truck(&self, i: Id, here: Id, next: Id, plan: &Plan, access: &Access) -> Option<(usize, Minute)> {
        if self.s.lifts.trucks.iter().all(|t| t.parked != here || t.driver.is_some()) {
            return None;
        }
        let d = &self.s.data;
        let me = &d.people[i];
        if access.mode != Mode::Foot
            || me.age < 18
            || me.machine.is_some()
            || me.born_at.is_some()
            || self.clinic_recovery_pending(i)
            || matches!(self.clinic_role(i), Some(ClinicRole::Escort))
            || self.driving_freight(i, here, next)
            || self.trek_of(i).is_some()
            || plan.why.as_ref().is_some_and(|w| w.provider == exercise::OFFER || w.provider == exercise::RECOVERY)
        {
            return None;
        }
        let metres = self.truck_road(here, next)?;
        let free: Vec<usize> = self
            .s
            .lifts
            .trucks
            .iter()
            .enumerate()
            .filter(|(_, t)| t.parked == here && t.driver.is_none())
            .map(|(k, _)| k)
            .collect();
        let &slot = free.first()?;
        // Out at the far end, the last truck waits for the last one down.
        if d.rooms[here].parent == next && free.len() == 1 && !self.under(me.home, here) {
            let others = (0..self.agents.len()).any(|j| {
                let (p, a) = (&d.people[j], self.get(j));
                j != i
                    && p.is_active()
                    && p.machine.is_none()
                    && p.age >= 6
                    && self.under(a.room, here)
                    && !self.under(p.home, here)
                    && !(a.act == Travel && a.room == here && a.target == next)
            });
            if others {
                return None;
            }
        }
        let minutes = (metres / SPEED + START + PARK).ceil() as Minute;
        let foot = self.paced_minutes(i, self.leg_minutes(here, next));
        (minutes < foot).then_some((slot, minutes))
    }

    /// `i` has just set out from `here` in truck `slot`.
    pub(super) fn take_truck(&mut self, slot: usize, i: Id, here: Id, next: Id) {
        let a = self.get(i);
        let (start, end) = (a.start, a.end);
        let lifts = &self.s.lifts;
        let taken: Vec<u8> = lifts
            .trucks
            .iter()
            .enumerate()
            .filter(|(k, t)| *k != slot && t.parked == next && t.driver.is_none())
            .map(|(_, t)| t.bay)
            .chain(lifts.recent.iter().filter(|r| !r.settled && r.to == next).map(|r| r.bays[1]))
            .collect();
        let to_bay = (0..u8::MAX).find(|b| !taken.contains(b)).unwrap_or(0);
        let serial = lifts.next;
        let run = Run {
            serial,
            truck: slot,
            driver: i,
            from: here,
            to: next,
            start,
            end,
            pace: self.s.data.leg(here, next).length() / SPEED,
            bays: [lifts.trucks[slot].bay, to_bay],
            stops: vec![],
            planned: false,
            settled: false,
            event: None,
        };
        let lifts = &mut self.s.lifts;
        lifts.next += 1;
        lifts.trucks[slot].driver = Some(i);
        lifts.recent.push(run);
    }

    /// The driver has arrived, or has been taken off the road.
    pub(super) fn release_truck(&mut self, i: Id, arrival: Option<Id>) {
        let Some(slot) = self.truck_of(i) else { return };
        let lifts = &mut self.s.lifts;
        lifts.trucks[slot].driver = None;
        let Some(run) = lifts.recent.iter_mut().rev().find(|r| r.truck == slot && r.driver == i) else { return };
        match arrival {
            Some(to) if to == run.to => {
                lifts.trucks[slot].parked = to;
                lifts.trucks[slot].bay = run.bays[1];
            }
            _ if run.settled => {}
            _ => {
                // It never left, as far as the island is concerned.
                run.settled = true;
                for s in &mut run.stops {
                    if s.met == Met::Ahead {
                        s.met = Met::Gone;
                    }
                }
            }
        }
    }

    /// Someone the truck could come up behind on this stretch.
    fn on_the_road(&self, j: Id, from: Id, to: Id) -> bool {
        let a = self.get(j);
        a.act == Travel
            && a.room == from
            && a.target == to
            && a.crossing.is_none()
            && a.end > a.start
            && self.active_resident(j).is_some_and(|p| p.machine.is_none() && p.born_at.is_none() && p.age >= 6)
            && self.shared_ride(j).is_none()
            && !self.on_bike(j)
            && self.truck_of(j).is_none()
            && self.spill_of(j).is_none()
            && self.trek_of(j).is_none()
            && self.roadside_position(j).is_none()
            && !self.driving_freight(j, from, to)
            && !self.riding_service(j)
    }

    fn places(&self, j: Id) -> u32 {
        let p = &self.s.data.people[j];
        let body = self.s.data.bodies[p.body].key.as_str();
        if p.age < 14 {
            1
        } else if body.contains("dragon") || body.contains("wolf") {
            3
        } else {
            2
        }
    }

    fn lift_grudge(&self, x: Id, y: Id) -> bool {
        self.get(x).bonds.get(&y).is_some_and(|b| b.feud.is_some() || b.rift.is_some())
    }

    /// After this minute's plans are under way: a truck that has just
    /// pulled away finds out whom it will come up behind, and what each
    /// of them and the driver will make of it.
    pub(crate) fn plan_lifts(&mut self) {
        let now = self.s.clock.now;
        for k in 0..self.s.lifts.recent.len() {
            let run = &self.s.lifts.recent[k];
            if run.planned || run.settled {
                continue;
            }
            let (driver, from, to, start, pace) = (run.driver, run.from, run.to, run.start, run.pace);
            let d = &self.s.data;
            let metres = d.leg(from, to).length();
            let past = PAST / metres;
            let spoken: Vec<Id> = self
                .s
                .lifts
                .recent
                .iter()
                .filter(|r| !r.settled)
                .flat_map(|r| r.stops.iter().filter(|s| s.met != Met::Gone && s.answer == Answer::Aboard).map(|s| s.who))
                .collect();
            let mut ahead: Vec<Id> = (0..self.agents.len()).filter(|&j| j != driver && !spoken.contains(&j) && self.on_the_road(j, from, to)).collect();
            let (mut t0, mut f0) = (start as f64 + START, 0.);
            let mut stops: Vec<Stop> = vec![];
            let (mut bed, mut cab, mut seat) = (0u32, false, 2u8);
            while !ahead.is_empty() {
                // Whoever the truck reaches next.
                let meet = |j: Id| {
                    let a = self.get(j);
                    let (s, took) = (a.start as f64, (a.end - a.start) as f64);
                    if took <= pace * 1.2 {
                        return None;
                    }
                    let t = (past - f0 + t0 / pace - s / took) / (1. / pace - 1. / took);
                    let f = (t - s) / took;
                    (t >= t0 - 1e-9 && f <= 0.93 && f + past < 0.985 && t + 1.5 < a.end as f64).then_some((t.max(t0), f))
                };
                let Some((j, t, f)) = ahead.iter().filter_map(|&j| meet(j).map(|(t, f)| (j, t, f))).min_by(|a, b| a.1.total_cmp(&b.1)) else { break };
                ahead.retain(|&x| x != j);
                let a = self.get(j);
                let took = (a.end - a.start) as f64;
                let left = (1. - f) * took;
                let me = &d.people[j];
                let wants_cab = (me.age >= 62 || me.age < 10) && !cab;
                let room = wants_cab || (bed + self.places(j) <= BED && seat < 14);
                let strolling = a.plan.as_ref().and_then(|p| p.why.as_ref()).is_some_and(|w| w.provider == exercise::OFFER || w.provider == exercise::RECOVERY)
                    || a.session.is_some_and(|h| matches!(d.hobby(h).key.as_str(), "hiking" | "walking" | "running"));
                let answer = if self.lift_grudge(driver, j) {
                    Answer::Passed(Why::Grudge)
                } else if !room {
                    Answer::Passed(Why::Full)
                } else if self.lift_grudge(j, driver) {
                    Answer::WavedOn(Why::Grudge)
                } else if left < NEAR {
                    Answer::WavedOn(Why::Near)
                } else if strolling {
                    Answer::WavedOn(Why::Walk)
                } else {
                    Answer::Aboard
                };
                let hold = match answer {
                    Answer::Aboard => BOARD,
                    Answer::WavedOn(_) => WORD,
                    Answer::Passed(_) => 0.,
                };
                let place = if answer != Answer::Aboard {
                    0
                } else if wants_cab {
                    cab = true;
                    1
                } else {
                    bed += self.places(j);
                    seat += 1;
                    seat - 1
                };
                stops.push(Stop { who: j, at: t, frac: f, pull: f + past, hold, answer, began: a.start, took, seat: place, met: Met::Ahead });
                if hold > 0. {
                    (t0, f0) = (t + hold, f + past);
                }
            }
            let run = &mut self.s.lifts.recent[k];
            run.stops = stops;
            run.planned = true;
            let end = ((run.arrives() + PARK).ceil() as Minute).max(now + 1);
            let was = run.end;
            if end != was && self.get(driver).end == was && self.s.clock.queue.remove(&(was, driver)) {
                self.s.clock.schedule(end, driver);
                self.edit(driver).end = end;
            }
            self.s.lifts.recent[k].end = self.get(driver).end;
        }
    }

    /// The next minute a truck has something to settle.
    pub(crate) fn lift_deadline(&self) -> Minute {
        let now = self.s.clock.now;
        self.s
            .lifts
            .recent
            .iter()
            .filter(|r| !r.settled)
            .flat_map(|r| r.stops.iter().filter(|s| s.met == Met::Ahead).map(|s| s.at.floor() as Minute).chain([r.end]))
            .map(|t| t.max(now + 1))
            .min()
            .unwrap_or(Minute::MAX)
    }

    fn make_trucks(&mut self) {
        self.s.lifts.made = true;
        let d = &self.s.data;
        let mut trucks = vec![];
        for (key, n) in STANDS {
            let Some(room) = d.rooms.iter().position(|r| r.key == key && r.outdoor) else { continue };
            for bay in 0..n {
                trucks.push(Truck { parked: room, bay: bay as u8, driver: None });
            }
        }
        self.s.lifts.trucks = trucks;
    }

    /// Each minute: whoever a truck has come up behind gets in or does
    /// not, and a truck that has arrived is written up.
    pub(crate) fn update_lifts(&mut self) {
        if !self.s.lifts.made {
            self.make_trucks();
        }
        let now = self.s.clock.now;
        for k in 0..self.s.lifts.recent.len() {
            if self.s.lifts.recent[k].settled || !self.s.lifts.recent[k].planned {
                continue;
            }
            let (from, to, end, driver, start, truck) = {
                let r = &self.s.lifts.recent[k];
                (r.from, r.to, r.end, r.driver, r.start, r.truck)
            };
            for n in 0..self.s.lifts.recent[k].stops.len() {
                let s = self.s.lifts.recent[k].stops[n].clone();
                if s.met != Met::Ahead || s.at.floor() as Minute > now {
                    continue;
                }
                let j = s.who;
                let there = self.on_the_road(j, from, to) && self.get(j).start == s.began && self.get(j).end > now && end > now;
                let driving = self.s.lifts.trucks.get(truck).is_some_and(|t| t.driver == Some(driver)) && self.get(driver).start == start;
                if !there || !driving {
                    self.s.lifts.recent[k].stops[n].met = Met::Gone;
                    continue;
                }
                self.s.lifts.recent[k].stops[n].met = Met::Done;
                match s.answer {
                    Answer::Aboard => {
                        let was = self.get(j).end;
                        if was != end && self.s.clock.queue.remove(&(was, j)) {
                            self.s.clock.schedule(end, j);
                            self.edit(j).end = end;
                        }
                        self.s.lifts.given += 1;
                        self.lift_boarded(k, n);
                    }
                    Answer::Passed(why) | Answer::WavedOn(why) => self.lift_refused(k, n, why),
                }
            }
            if now >= end {
                self.settle_run(k);
            }
        }
        let all = &mut self.s.lifts.recent;
        while all.len() > KEPT && all[0].settled {
            all.remove(0);
        }
    }

    fn road_name(&self, from: Id, to: Id) -> String {
        let d = &self.s.data;
        let far = if d.rooms[from].parent == to { from } else { to };
        format!("the {} road", d.rooms[far].name.trim_start_matches("The "))
    }

    /// Someone has a foot on the bumper: what was said over the engine.
    fn lift_boarded(&mut self, k: usize, n: usize) {
        let run = self.s.lifts.recent[k].clone();
        let s = &run.stops[n];
        let (driver, j) = (run.driver, s.who);
        let d = &self.s.data;
        let (nd, nj) = (first(&d.people[driver].name).to_string(), first(&d.people[j].name).to_string());
        let road = self.road_name(run.from, run.to);
        let already = run.stops[..n].iter().filter(|x| x.answer == Answer::Aboard && x.met == Met::Done).count();
        let left = span(((1. - s.frac) * s.took).round() as u64);
        let roll = |salt: usize, of: u64| (draw(self.s.seed, j * 59 + driver * 7 + salt, run.start + n as u64) % of) as usize;
        let age = d.people[j].age;
        let (ask, answer): (String, String) = if s.seat == 1 && age >= 62 {
            (
                [format!("Front seat, {nj}. Don't argue."), "In the front with you. The back's for the young.".to_string(), format!("{nj}! You'll want the seat with springs.")][roll(1, 3)].clone(),
                ["I can climb. I just don't care to.", "It has one spring. I can feel which.", "I was walking perfectly well."][roll(2, 3)].to_string(),
            )
        } else if s.seat == 1 {
            ("Up in the front, small one.".to_string(), ["Can I do the horn?", "Is it fast?", "I wasn't tired."][roll(2, 3)].to_string())
        } else if already >= 4 {
            (
                ["Shove up back there. One more.", "There's always room for one more.", "Breathe in, the lot of you."][roll(1, 3)].to_string(),
                ["There is not room. Move your tail.", "Whose elbow is that?", "Is that the spare wheel or somebody's knee?"][roll(2, 3)].to_string(),
            )
        } else if already >= 1 {
            (
                ["You as well? Get in.", "Hop up. Mind the others.", "Anybody else behind you?"][roll(1, 3)].to_string(),
                ["Budge over.", "Evening, all.", "Is this the fast one or the other one?"][roll(2, 3)].to_string(),
            )
        } else {
            (
                ["Get in. It's a long way to be stubborn.", "Going my way? You are now.", "Mind the spare wheel.", "I've room. I've nothing but room."][roll(1, 4)].to_string(),
                ["I'd have got there.", "You're a saint with a bad clutch.", "I heard you coming a mile off.", "My feet thank you. The rest of me will see."][roll(2, 4)].to_string(),
            )
        };
        let text = if already == 0 {
            format!("{nd} came up behind {nj} on {road} and stopped the truck. {nj} had {left} still to walk, and climbed in.")
        } else {
            format!("{nd} stopped the truck on {road} again, for {nj}, who made {} in it.", count(already + 2))
        };
        let event = self.log(driver, SYSTEM, "stopped for", Some(j), text, Payload::Lift { serial: run.serial }, vec![]);
        if let Some(e) = self.s.event_mut(event) {
            e.said = vec![Line { who: driver, text: ask }, Line { who: j, text: answer }];
        }
        if self.s.lifts.recent[k].event.is_none() {
            self.s.lifts.recent[k].event = Some(event);
        }
    }

    /// A lift that was not taken, or not offered, where that says
    /// something about the two of them.
    fn lift_refused(&mut self, k: usize, n: usize, why: Why) {
        let run = self.s.lifts.recent[k].clone();
        let s = &run.stops[n];
        let (driver, j) = (run.driver, s.who);
        let (nd, nj) = (first(&self.name(driver)).to_string(), first(&self.name(j)).to_string());
        let road = self.road_name(run.from, run.to);
        let aboard = run.riders_at(s.at);
        let left = ((1. - s.frac) * s.took).round() as u64;
        let pick = (draw(self.s.seed, j * 59 + driver, run.start) % 3) as usize;
        let mut said: Vec<Line> = vec![];
        let (kind, text) = match (s.answer, why) {
            (Answer::Passed(_), Why::Full) => {
                said.push(Line { who: j, text: ["I'll walk, then. I was walking anyway.", "Wave harder, why don't you.", "Save me some supper!"][pick].into() });
                (
                    "no room",
                    format!("{nd}'s truck came up behind {nj} on {road} with {} already in the back and nowhere to put another. {nd} lifted a hand off the wheel. {nj} had {} still to walk.", count(aboard), span(left)),
                )
            }
            (Answer::Passed(_), _) => (
                "drove past",
                format!("{nd} drove past {nj} on {road} without slowing. There was room in the back. {nj} had {} still to walk.", span(left)),
            ),
            (Answer::WavedOn(_), Why::Grudge) => {
                said.push(Line { who: driver, text: ["Get in. It's a long way.", "I'm stopping, aren't I?", "Suit yourself."][pick].into() });
                (
                    "would not get in",
                    format!("{nd} stopped the truck on {road} for {nj}. {nj} kept walking and did not look round, with {} still to go.", span(left)),
                )
            }
            (Answer::WavedOn(_), Why::Walk) => {
                said.push(Line { who: driver, text: "Lift?".into() });
                said.push(Line { who: j, text: ["I'm out for the walk. Go on.", "And waste the evening? No.", "My legs asked for this. Go on."][pick].into() });
                ("waved it on", format!("{nd} stopped the truck on {road} for {nj}, who was out for the walk and said so."))
            }
            // Nearly at the door: nothing worth writing down.
            _ => return,
        };
        let event = self.log(driver, SYSTEM, kind, Some(j), text, Payload::Lift { serial: run.serial }, vec![]);
        if let Some(e) = self.s.event_mut(event) {
            e.said = said;
        }
        if matches!(why, Why::Full) {
            self.remember(j, event, format!("{nd}'s truck went past me full on {road}. I walked the rest."));
        }
    }

    /// The truck is in: who it brought, and what that leaves.
    fn settle_run(&mut self, k: usize) {
        self.s.lifts.recent[k].settled = true;
        let run = self.s.lifts.recent[k].clone();
        let riders: Vec<&Stop> = run.stops.iter().filter(|s| s.answer == Answer::Aboard && s.met == Met::Done).collect();
        if riders.is_empty() {
            return;
        }
        let driver = run.driver;
        let d = &self.s.data;
        let nd = first(&d.people[driver].name).to_string();
        let name = |j: Id| first(&d.people[j].name).to_string();
        let road = self.road_name(run.from, run.to);
        let place = d.rooms[run.to].spoken();
        let saved = |s: &Stop| (s.began as f64 + s.took - run.end as f64).max(0.).round() as u64;
        let most = riders.iter().map(|s| saved(s)).max().unwrap_or(0);
        let pick = (draw(self.s.seed, driver * 61 + riders[0].who, run.start) % 3) as usize;
        let first_in = riders[0].who;
        let carried = riders.len();
        let spared: Vec<(Id, u64)> = riders.iter().map(|s| (s.who, saved(s))).collect();
        // One in the truck was said at the roadside; a truckful is news.
        let event = if carried >= 2 {
            let mut names: Vec<String> = riders.iter().map(|s| name(s.who)).collect();
            let last = names.pop().unwrap_or_default();
            let list = format!("{} and {last}", names.join(", "));
            let back = riders.iter().filter(|s| s.seat >= 2).count();
            let mut text = format!("{nd} drove {road} and stopped for everyone on it: {list}.");
            if back >= 4 {
                write!(text, " The truck came into {place} with {} in the back, tails over the sides.", count(back)).unwrap();
            } else {
                write!(text, " {} of them rode into {place} together.", capital(&count(carried + 1))).unwrap();
            }
            write!(text, " It saved the longest walk {}.", span(most)).unwrap();
            let last_in = riders[carried - 1].who;
            let said = vec![
                Line { who: driver, text: ["Everybody out. Mind the tailgate, it bites.", "That's as far as it goes. Out.", "Count your tails before you get down."][pick].into() },
                Line { who: last_in, text: ["I can't feel my leg. Is this my leg?", "Same time tomorrow?", "I was on the spare wheel the whole way."][pick].into() },
            ];
            let event = self.log(driver, SYSTEM, "gave a lift", Some(first_in), text, Payload::Lift { serial: run.serial }, run.event.into_iter().collect());
            if let Some(e) = self.s.event_mut(event) {
                e.said = said;
            }
            event
        } else {
            run.event.unwrap_or(0)
        };
        self.s.lifts.recent[k].event = Some(event);
        for (j, spared) in spared {
            for (a, b) in [(driver, j), (j, driver)] {
                let bond = self.edit(a).bonds.entry(b).or_default();
                if bond.familiar < 6 {
                    bond.familiar += 1;
                }
                if a == j && spared >= 20 {
                    bond.trust = (bond.trust + 1).min(40);
                }
                if bond.cause == 0 {
                    bond.cause = event;
                }
            }
            if spared >= 30 {
                self.remember(j, event, format!("{nd} stopped the truck for me on {road}. I was in {} early.", span(spared)));
            }
        }
        if carried >= 3 {
            self.remember(driver, event, format!("I brought {} down {road} in the back of the truck.", count(carried)));
        }
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

fn count(n: usize) -> String {
    match n {
        0..=12 => ["nobody", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"][n].into(),
        _ => n.to_string(),
    }
}

fn span(minutes: u64) -> String {
    match minutes {
        0..=1 => "a minute".into(),
        2..=49 => format!("{minutes} minutes"),
        50..=70 => "an hour".into(),
        71..=100 => "an hour and a half".into(),
        101..=135 => "two hours".into(),
        _ => format!("{} hours", (minutes + 30) / 60),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(stops: Vec<Stop>) -> Run {
        Run { serial: 0, truck: 0, driver: 0, from: 0, to: 1, start: 100, end: 130, pace: 20., bays: [0, 0], stops, planned: true, settled: false, event: None }
    }

    fn stop(at: f64, frac: f64, hold: f64, answer: Answer) -> Stop {
        Stop { who: 5, at, frac, pull: frac + 0.01, hold, answer, began: 60, took: 150., seat: 2, met: Met::Ahead }
    }

    #[test]
    fn a_truck_stands_while_someone_climbs_in_and_arrives_later_for_it() {
        let empty = run(vec![]);
        let one = run(vec![stop(110.4, 0.49, BOARD, Answer::Aboard)]);
        assert!((empty.arrives() - 120.4).abs() < 1e-9);
        assert_eq!(one.frac_at(110.5), (0.5, Some(0)));
        assert!(!one.moving(110.5) && one.moving(112.));
        assert!((one.arrives() - (empty.arrives() + BOARD)).abs() < 1e-6);
        // Rolling again from where it stood, not from where it would have been.
        let (f, held) = one.frac_at(110.4 + BOARD + 1.);
        assert!(held.is_none() && (f - 0.55).abs() < 1e-9);
    }

    #[test]
    fn driving_past_costs_the_truck_nothing() {
        let past = run(vec![stop(110.4, 0.49, 0., Answer::Passed(Why::Full))]);
        assert!((past.arrives() - run(vec![]).arrives()).abs() < 1e-9);
        assert!(past.frac_at(110.5).1.is_none());
    }

    #[test]
    fn bed_places_do_not_share_a_spot() {
        let seats: Vec<[f64; 3]> = (0..14).map(seat_offset).collect();
        for a in 0..seats.len() {
            for b in a + 1..seats.len() {
                let gap = (seats[a][0] - seats[b][0]).hypot(seats[a][1] - seats[b][1]);
                assert!(gap > 0.2, "seats {a} and {b} are {gap} m apart");
            }
        }
    }

    /// Ten days of the whole island: trucks are driven, people are picked
    /// up, and everyone who was arrives when the truck does.
    #[test]
    fn the_last_one_down_brings_the_others() {
        let mut sim = Sim::new(42, EVERYONE);
        let (mut most, mut drives, mut kinds) = (0, 0, BTreeMap::<String, u32>::new());
        let mut seen = BTreeSet::new();
        for minute in 1..=10 * 1440u64 {
            sim.advance(minute);
            for r in sim.lift_runs() {
                let riders: Vec<&Stop> = r.stops.iter().filter(|s| s.answer == Answer::Aboard && s.met == Met::Done).collect();
                if !r.settled {
                    for s in &riders {
                        let a = sim.get(s.who);
                        if a.act == Travel && a.start == s.began {
                            assert_eq!(a.end, r.end, "{} is in the truck and arrives with it", sim.name(s.who));
                            assert!(sim.in_truck(s.who));
                        }
                    }
                    let mut places: Vec<u8> = r.aboard().map(|(_, seat)| seat).collect();
                    places.sort();
                    places.dedup();
                    assert_eq!(places.len(), r.aboard().count(), "two in one seat");
                }
                if r.settled && seen.insert(r.serial) {
                    drives += 1;
                    most = most.max(riders.len());
                    if let Some(e) = r.event.and_then(|e| sim.s.events.iter().find(|x| x.id == e)) {
                        println!("{:>2}d {:02}:{:02} {}", e.time / 1440, e.time % 1440 / 60, e.time % 60, e.detail);
                        for l in &e.said {
                            println!("          {}: {}", sim.name(l.who), l.text);
                        }
                    }
                }
            }
            for t in sim.trucks() {
                assert!(sim.s.data.rooms[t.parked].outdoor);
            }
        }
        for e in sim.s.events.iter().filter(|e| e.system == SYSTEM) {
            *kinds.entry(e.kind.clone()).or_default() += 1;
            if e.kind != "gave a lift" {
                println!("   {} | {}", e.kind, e.detail);
            }
        }
        println!("drives {drives}, lifts {}, most in one truck {most}, events kept {kinds:?}", sim.lifts_given());
        for t in sim.trucks() {
            println!("truck at {}", sim.s.data.rooms[t.parked].key);
        }
        assert!(drives >= 20, "only {drives} drives in ten days");
        assert!(sim.lifts_given() >= 10, "only {} lifts in ten days", sim.lifts_given());
        assert!(most >= 3, "never more than {most} in the truck");
    }
}
