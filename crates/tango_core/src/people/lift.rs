// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Going by the truck (`crate::truck`). There is nothing to arrange for it:
//! anybody whose day has them at the other end of its road, and who would be
//! there sooner by it than on foot, goes and stands in the row beside it,
//! climbs up when it is their turn and gets down at the far end.
//!
//! Whoever drives it has the day everybody else has, except that when it is
//! nearly time to go they are at the wheel. When it has pulled up for a
//! rover they get down, do what any neighbour would, and tie on a rope if
//! the rover is on its wheels and wants one.

use super::*;
use crate::game::events::TruckEvent;
use crate::truck::{self, AT_WHEEL, OPEN, Pause, RIDE, Rope, SEATS, SLIP, Truck, WHEEL};

/// Seconds it takes to climb up to a seat, or down from it.
const CLIMB: f32 = 1.7;
/// Seconds down at the end of a rover, tying the rope on or getting it off.
const KNOT: f32 = 2.4;
/// Seconds the driver gives a rover that needs a hand before going on.
const STAYS: f32 = 45.0;
/// Turns come round this often for making up one's mind, s.
const THINKS: f32 = 0.25;

/// Somebody's ride on the truck, or their wait for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lift {
    /// The stop they get on at.
    pub from: usize,
    /// Their place in the row there.
    place: usize,
    pub(super) spot: Spot,
    /// Which seat they are in or climbing to.
    pub seat: Option<usize>,
    /// Where they got up from or are getting down to.
    foot: Vec2,
}

impl Resident {
    /// Whoever this is drives the truck.
    pub fn at_the_wheel(mut self) -> Resident {
        self.drives = true;
        self.hardy = true;
        self
    }

    /// Up on the truck, or on the way up or down.
    pub fn in_truck(&self) -> bool {
        matches!(self.doing, Doing::Boarding(_) | Doing::Aboard | Doing::Alighting(_))
    }

    /// On it with a roof over them.
    pub fn in_the_cab(&self) -> bool {
        self.in_truck() && self.lift.and_then(|l| l.seat).is_some_and(|s| s <= WHEEL + 1)
    }

    /// On it, or busy with the rope from it: `step` here moves them.
    pub(super) fn with_truck(&self) -> bool {
        self.in_truck() || matches!(self.doing, Doing::ToRope | Doing::Roping(_))
    }

    pub fn climbing(&self) -> bool {
        matches!(self.doing, Doing::Boarding(_) | Doing::Alighting(_))
    }

    /// What a neighbour would say of somebody going by the truck.
    pub fn lift_line(&self) -> Option<String> {
        let to = |from: usize| if from == SLIP { "Saltgrass" } else { crate::island::WEST_SLIP };
        match self.doing {
            Doing::ToRope => return Some("getting down to see to a rover".into()),
            Doing::Roping(_) => return Some("seeing to the tow rope".into()),
            Doing::Aboard if self.drives => return Some("at the wheel of the truck".into()),
            _ if self.drives => return None,
            _ => {}
        }
        let lift = self.lift?;
        Some(match self.doing {
            Doing::Aboard => format!("riding the truck to {}", to(lift.from)),
            Doing::Boarding(_) => format!("climbing up on the truck for {}", to(lift.from)),
            Doing::Alighting(_) => "getting down off the truck".into(),
            Doing::At(_) => format!("waiting for the truck to {}", to(lift.from)),
            _ => format!("off to catch the truck to {}", to(lift.from)),
        })
    }

    /// Island minutes until they could be somewhere, setting out now, by
    /// whichever way is sooner.
    pub(super) fn reach(&self, minute: f32, from: Vec2, to: Vec2) -> f32 {
        let foot = self.on_foot(from.distance(to));
        if self.drives {
            return foot;
        }
        // Stood in the row for it, they have only the ride to come.
        if let Some(l) = self.lift
            && truck::between(from, to) == Some(l.from)
        {
            let goes = truck::wait(l.from, minute);
            return foot.min(if goes > 1200.0 { 0.0 } else { goes } + RIDE + self.on_foot(truck::stop(1 - l.from).distance(to)));
        }
        truck::catch(minute, from, to, |m| self.on_foot(m)).map_or(foot, |(_, there)| there.min(foot))
    }

    /// Island minutes it takes them to walk this far, near enough.
    pub(super) fn on_foot(&self, metres: f32) -> f32 {
        let pace = 0.66 * self.build.height * if self.young { 1.4 } else { 1.0 };
        metres * 1.15 / pace * crate::game::TIME_RATE as f32 / 60.0
    }

    /// Somebody mid-journey when the island is set to an hour: on the truck
    /// or in the row for it, going by when they started.
    pub(super) fn settle_lift(&mut self, k: usize, from: usize, aboard: bool) {
        self.lift = Some(Lift { from, place: k, spot: row(from, k), seat: aboard.then_some(usize::MAX), foot: truck::stop(from) });
    }

    fn sit(&mut self, truck: &Truck, seat: usize, world: &World) {
        let foot = truck.step_of(seat);
        self.lift = Some(Lift { from: self.lift.map_or(truck.from, |l| l.from), place: usize::MAX, spot: Spot { at: foot, face: 0.0, act: Act::Stand }, seat: Some(seat), foot });
        if !self.outdoors() {
            self.come_out(world);
        }
        self.doing = Doing::Aboard;
        self.path.clear();
        self.target = None;
        self.speed = 0.0;
        self.job = None;
        self.talk = None;
        self.reach = None;
        self.crouch = 0.0;
        self.seat = 1.0;
        (self.pos, self.heading) = truck.seat(seat);
    }
}

fn row(from: usize, k: usize) -> Spot {
    let (at, face) = truck::queue(from, k);
    Spot { at, face, act: Act::Stand }
}

/// The driver's own place on the ground, by the cab door.
fn door(truck: &Truck) -> Spot {
    let at = truck.step_of(WHEEL);
    let in_there = truck.to_world(Vec3::new(0.0, 0.0, -2.3)).xz();
    Spot { at, face: heading_to(in_there - at), act: Act::Stand }
}

/// Everybody's dealings with the truck, for one step. It is not a matter of
/// turns: whoever is on it goes where it goes.
#[allow(clippy::too_many_arguments)]
pub fn step(people: &mut [Resident], truck: &mut Truck, world: &World, rover: &mut Rover, bogged: f32, clock: f64, dt: f32, events: &mut Vec<Event>) {
    let minute = (clock.rem_euclid(86_400.0) / 60.0) as f32;
    settle(people, truck, world);
    // One at a time up over the tail.
    let mut climbing = people.iter().any(Resident::climbing);
    let beat = (clock / (dt as f64 * crate::game::TIME_RATE)).round() as u64;
    let every = (THINKS / dt) as u64;
    for i in 0..people.len() {
        if !people[i].outdoors() {
            if people[i].lift.is_some() && !people[i].drives {
                people[i].lift = None;
            }
            // Somebody asleep at home still has a truck to drive.
            if !people[i].drives {
                continue;
            }
        }
        match people[i].doing {
            Doing::Boarding(_) | Doing::Aboard | Doing::Alighting(_) => aboard(people, i, truck, world, rover, bogged, clock, &mut climbing, dt),
            Doing::ToRope | Doing::Roping(_) => rope(&mut people[i], i, truck, world, rover, dt, events),
            _ if people[i].drives => {
                people[i].lift = drivers_place(truck, clock, people[i].lift);
                climbing |= board(people, i, truck, clock, climbing);
            }
            Doing::Walking | Doing::At(_) => {
                if (beat + i as u64).is_multiple_of(every) {
                    decide(people, i, truck, minute);
                }
                climbing |= board(people, i, truck, clock, climbing);
            }
            // Called away to something else: somebody else can have the place.
            _ => people[i].lift = None,
        }
        make_way(&mut people[i], truck, world, dt);
    }
}

/// The driver is wanted at the cab door, or down at the slip with nowhere
/// else to be. Otherwise the day is their own.
fn drivers_place(truck: &Truck, clock: f64, was: Option<Lift>) -> Option<Lift> {
    let soon = truck.due(clock).is_none_or(|d| d < OPEN) || truck.stopped_at() == Some(SLIP);
    // It rocks on its springs, and the place beside it does not.
    let spot = was.map(|l| l.spot).filter(|s| s.at.distance(truck.step_of(WHEEL)) < 0.3).unwrap_or_else(|| door(truck));
    soon.then_some(Lift { from: truck.from, place: usize::MAX, spot, seat: None, foot: spot.at })
}

/// Is it worth going by the truck? If so, get in the row for it.
fn decide(people: &mut [Resident], i: usize, truck: &Truck, minute: f32) {
    let p = &people[i];
    let was = p.lift;
    let leg = (p.job.is_none() && p.station.is_none() && !p.riding() && p.basket.is_none())
        .then(|| match p.bound(minute, None, None) {
            Target::Home => p.door,
            Target::Spot(s) => s.at,
        })
        .and_then(|goal| Some((truck::between(p.at(), goal)?, goal)));
    let Some((from, goal)) = leg else {
        people[i].lift = None;
        return;
    };
    // Late is not gone: with it standing there they stay for it.
    let stays = was.is_some_and(|l| l.from == from) && truck.stopped_at() == Some(from);
    if !stays && p.reach(minute, p.at(), goal) >= p.on_foot(p.at().distance(goal)) - 1.0 {
        people[i].lift = None;
        return;
    }
    if was.is_some_and(|l| l.from == from) {
        return;
    }
    let taken = |k: usize| people.iter().any(|q| q.lift.is_some_and(|l| l.from == from && l.place == k));
    let place = (0..).find(|&k| !taken(k)).unwrap_or(0);
    people[i].lift = Some(Lift { from, place, spot: row(from, place), seat: None, foot: Vec2::ZERO });
}

/// Up onto it, if it is there with a place free and nobody else on the way up.
fn board(people: &mut [Resident], i: usize, truck: &mut Truck, clock: f64, climbing: bool) -> bool {
    let p = &people[i];
    let Some(lift) = p.lift else { return false };
    let there = matches!(p.doing, Doing::At(_)) && p.at().distance(lift.spot.at) < 0.6;
    let ready = if p.drives {
        // Back to the wheel for the next run, or with the rover seen to.
        truck.due(clock).map_or(truck.seen_to || truck.pause.is_none(), |d| d < AT_WHEEL)
    } else {
        truck.stopped_at() == Some(lift.from) && truck.open(clock)
    };
    if climbing || !there || !ready || p.carrying.is_some() {
        return false;
    }
    let seats = if p.drives { WHEEL..WHEEL + 1 } else { WHEEL + 1..SEATS.len() };
    // The bed first: that is what it is for.
    let Some(seat) = seats.rev().find(|&s| truck.seats[s].is_none()) else { return false };
    truck.take(seat, i, p.name);
    let p = &mut people[i];
    p.lift = Some(Lift { seat: Some(seat), foot: p.at(), ..lift });
    p.doing = Doing::Boarding(0.0);
    p.talk = None;
    p.path.clear();
    p.speed = 0.0;
    true
}

/// On it, or on the way up or down.
#[allow(clippy::too_many_arguments)]
fn aboard(people: &mut [Resident], i: usize, truck: &mut Truck, world: &World, rover: &Rover, bogged: f32, clock: f64, climbing: &mut bool, dt: f32) {
    let p = &mut people[i];
    let Some((lift, seat)) = p.lift.and_then(|l| Some((l, l.seat.filter(|&s| s < SEATS.len())?))) else {
        // Nobody is left hanging in the air.
        let at = truck.step_of(SEATS.len() - 1);
        p.land(Vec3::new(at.x, world.height(at.x, at.y), at.y), p.heading);
        p.lift = None;
        return;
    };
    let (sat, facing) = truck.seat(seat);
    p.speed = 0.0;
    p.crouch = 0.0;
    match p.doing {
        Doing::Aboard => {
            (p.pos, p.heading) = (sat, facing);
            p.seat = 1.0;
            // A look at a rover going by, and a wave if they know it.
            let near = rover.pos.distance(p.pos);
            p.gaze = (near < 16.0).then_some(rover.pos + Vec3::Y * 0.2);
            p.wave = (p.wave - dt).max(0.0);
            if near < 11.0 && p.met && clock - p.greeted > 3600.0 && p.cross == 0.0 {
                p.greeted = clock;
                p.wave = 1.8;
            }
            let down = if p.drives {
                let idle = truck.due(clock).is_some_and(|d| d > AT_WHEEL + 3.0);
                idle || truck.helping() && !truck.seen_to
            } else {
                truck.stopped_at().is_some_and(|at| at != lift.from)
            };
            if down && !*climbing {
                *climbing = true;
                p.doing = Doing::Alighting(0.0);
                let foot = truck.step_of(seat);
                p.lift = Some(Lift { foot, ..lift });
            }
        }
        Doing::Boarding(t) | Doing::Alighting(t) => {
            let up = matches!(p.doing, Doing::Boarding(_));
            let t = t + dt / CLIMB;
            let f = if up { t } else { 1.0 - t }.clamp(0.0, 1.0);
            // Over the tail or the sill first, and then along to the seat.
            let step = truck.step_of(seat);
            let sill = if seat > WHEEL + 1 { Vec3::new(0.0, truck::FLOOR, truck::TAIL - 0.35) } else { SEATS[seat].0 };
            let sill = truck.to_world(sill);
            let ground = |at: Vec2| Vec3::new(at.x, world.height(at.x, at.y), at.y);
            let part = |a: f32, b: f32| ((f - a) / (b - a)).clamp(0.0, 1.0);
            let from = if up { lift.foot } else { step };
            let mut at = ground(from.lerp(step, part(0.0, 0.3)));
            let over = part(0.3, 0.65);
            // Up before along: nobody goes through the tailgate.
            at = Vec3::new(at.x, 0.0, at.z).lerp(Vec3::new(sill.x, 0.0, sill.z), over * over) + Vec3::Y * (at.y + (sill.y - at.y) * (over * (2.0 - over)) + 0.22 * (over * std::f32::consts::PI).sin());
            at = at.lerp(sat, part(0.65, 1.0));
            p.pos = at;
            p.seat = part(0.72, 1.0);
            let to = if f < 0.65 { heading_to((sill - ground(step)).xz()) } else { facing };
            p.turn(to, dt * 1.6);
            p.stride += dt * 0.9;
            p.doing = if up { Doing::Boarding(t) } else { Doing::Alighting(t) };
            if t >= 1.0 && up {
                p.doing = Doing::Aboard;
            } else if t >= 1.0 {
                truck.seats[seat] = None;
                p.land(ground(step), p.heading);
                p.lift = None;
                p.seat = 0.0;
                // On its wheels with the driver down beside it, it gets the rope.
                let upright = !rover.tipped() && !rover.flooded;
                if p.drives && truck.helping() && (truck.rope.is_some() || upright && bogged <= BOGGED) {
                    p.doing = Doing::ToRope;
                }
            }
        }
        _ => {}
    }
}

/// Over to the end of the rover with the rope, and tie it; or, if it is on
/// already, get it off.
fn rope(p: &mut Resident, me: usize, truck: &mut Truck, world: &World, rover: &mut Rover, dt: f32, events: &mut Vec<Event>) {
    let nose = truck.rope.map_or_else(|| truck.nearer_end(rover), |r| r.nose);
    let eye = Truck::eye(rover, nose);
    let off = rover.vel.length() > 0.8 || rover.tipped() || !truck.helping() || eye.distance(truck.pos) > 14.0;
    if off {
        truck.seen_to = true;
        p.doing = Doing::Pause(0.0);
        return;
    }
    p.gaze = Some(eye);
    let out = (rover.forward().xz() * if nose { 1.0 } else { -1.0 }).normalize_or(Vec2::Y);
    // To one side of the rope, so as not to be stood on it.
    let stand = eye.xz() + out * (p.radius() + 0.32) + Vec2::new(-out.y, out.x) * 0.25;
    match p.doing {
        Doing::ToRope => {
            p.stuck = p.stuck.min(20.0);
            if help::round_to(p, world, rover, stand, out, |me| eye.xz() - me, dt) {
                p.doing = Doing::Roping(0.0);
            } else if p.stuck > 12.0 {
                p.stuck = 0.0;
                truck.seen_to = true;
                p.doing = Doing::Walking;
            }
        }
        Doing::Roping(t) => {
            p.speed = 0.0;
            p.turn(heading_to(eye.xz() - p.at()), dt);
            p.reach = Some(eye);
            let down = p.stoop(eye.y);
            p.crouch += (down - p.crouch).clamp(-1.6 * dt, 1.6 * dt);
            p.doing = Doing::Roping(t + dt);
            if t < KNOT {
                return;
            }
            if truck.rope.take().is_some() {
                events.push(Event::Truck(TruckEvent::Unroped(me)));
            } else {
                truck.rope = Some(Rope { nose, tension: 0.0 });
                events.push(Event::Truck(TruckEvent::Roped(me)));
            }
            truck.seen_to = true;
            p.reach = None;
            p.target = None;
            p.doing = Doing::Walking;
        }
        _ => {}
    }
}

/// Everybody who should be on it is, after a load or a change of hour; and
/// with everybody back in, it can go on.
fn settle(people: &mut [Resident], truck: &mut Truck, world: &World) {
    for (name, seat) in std::mem::take(&mut truck.waiting) {
        if let Some(i) = people.iter().position(|p| p.name == name) {
            if people[i].lift.is_none() {
                people[i].settle_lift(0, truck.from, true);
            }
            people[i].sit(truck, seat, world);
            truck.take(seat, i, people[i].name);
        }
    }
    // A seat is only somebody's while they are in it.
    for seat in 0..SEATS.len() {
        if let Some(i) = truck.seats[seat]
            && !people.get(i).is_some_and(|p| p.in_truck() && p.lift.is_some_and(|l| l.seat == Some(seat)))
        {
            truck.seats[seat] = None;
        }
    }
    for i in 0..people.len() {
        let p = &people[i];
        // Under way with nobody at the wheel is no way to be.
        let driving = p.drives && truck.along.is_some() && truck.pause.is_none() && !p.in_truck() && truck.seats[WHEEL].is_none();
        let unseated = p.lift.is_some_and(|l| l.seat == Some(usize::MAX));
        if !driving && !unseated {
            continue;
        }
        let seat = if p.drives { Some(WHEEL) } else { (WHEEL + 1..SEATS.len()).rev().find(|&s| truck.seats[s].is_none()) };
        match seat.filter(|_| truck.along.is_some()) {
            Some(seat) => {
                truck.take(seat, i, people[i].name);
                people[i].sit(truck, seat, world);
            }
            None => people[i].lift = None,
        }
    }
    let Some(Pause::Rover(t)) = truck.pause else { return };
    let away = people.iter().any(|p| p.drives && p.doing != Doing::Aboard);
    if !truck.seen_to && t > STAYS && !people.iter().any(|p| p.drives && matches!(p.doing, Doing::ToRope | Doing::Roping(_) | Doing::Righting(_) | Doing::Charging(_))) {
        truck.seen_to = true;
    }
    if truck.seen_to && !away && truck.seats[WHEEL].is_some() && !people.iter().any(Resident::climbing) {
        truck.carry_on();
    }
}

/// Does a straight walk between two spots in its frame go through it, for
/// somebody this wide?
fn through(a: Vec2, b: Vec2, girth: f32) -> bool {
    let mid = Vec2::new(0.0, 0.5 * (truck::TAIL - truck::NOSE));
    let half = Vec2::new(truck::HALF_WIDTH, 0.5 * (truck::TAIL + truck::NOSE)) + girth;
    let (from, way) = (a - mid, b - a);
    let (mut near, mut far) = (0.0f32, 1.0f32);
    for k in 0..2 {
        if way[k].abs() < 1e-4 {
            if from[k].abs() >= half[k] {
                return false;
            }
            continue;
        }
        let (s, t) = ((-half[k] - from[k]) / way[k], (half[k] - from[k]) / way[k]);
        near = near.max(s.min(t));
        far = far.min(s.max(t));
    }
    near < far
}

/// The ways people know go by what stands on the ground, which it does not
/// for long. Round it by whichever corner is the shortest way.
fn skirt(p: &mut Resident, truck: &Truck) {
    let Some(&next) = p.path.first().filter(|_| truck.speed < 0.3) else { return };
    let flat = |v: Vec2| truck.local(Vec3::new(v.x, truck.pos.y, v.y)).xz();
    let (a, b, girth) = (flat(p.at()), flat(next), p.radius());
    if !through(a, b, girth) {
        return;
    }
    // Further out than they need come to a corner before they make for the
    // next, or they would be sent back from one to the other for good.
    let out = girth + feet::CORNER + 0.1;
    let (x, front, back) = (truck::HALF_WIDTH + out, -truck::NOSE - out, truck::TAIL + out);
    let corners = [Vec2::new(-x, front), Vec2::new(x, front), Vec2::new(-x, back), Vec2::new(x, back)];
    let far = |c: Vec2| a.distance(c) + c.distance(b) + if through(c, b, girth) { 3.0 } else { 0.0 };
    let by = corners.into_iter().filter(|&c| c.distance(a) > 0.3 && !through(a, c, girth)).min_by(|&c, &d| far(c).total_cmp(&far(d)));
    if let Some(by) = by {
        p.path.insert(0, truck.to_world(Vec3::new(by.x, 0.0, by.y)).xz());
    }
}

/// Nobody stands inside it, and nobody stays in front of it.
fn make_way(p: &mut Resident, truck: &Truck, world: &World, dt: f32) {
    if p.in_truck() || !p.outdoors() || p.pos.distance_squared(truck.pos) > 100.0 || balance::loose(p) || p.riding() {
        return;
    }
    skirt(p, truck);
    let l = truck.local(p.pos);
    let girth = p.radius();
    let mid = 0.5 * (truck::TAIL - truck::NOSE);
    let long = 0.5 * (truck::TAIL + truck::NOSE);
    let room = Vec2::new(truck::HALF_WIDTH + girth - l.x.abs(), long + girth - (l.z - mid).abs());
    let side = if l.x < 0.0 { -1.0 } else { 1.0 };
    let by = if room.x > 0.0 && room.y > 0.0 {
        // Out by the nearest way, and on round whichever end they want.
        let mut by = if room.x < room.y { Vec3::X * side * room.x } else { Vec3::Z * (l.z - mid).signum() * room.y };
        if p.speed > 0.1 {
            let want = truck.rot.inverse() * p.forward();
            by += if room.x < room.y { Vec3::Z * want.z.signum() } else { Vec3::X * side } * p.pace() * 0.7 * dt;
        }
        by
    } else if truck.speed > 1.0 && p.free() {
        let ahead = if truck.backing { l.z - truck::TAIL } else { -l.z - truck::NOSE };
        let short = truck::HALF_WIDTH + girth + 0.7 - l.x.abs();
        if !(0.0..2.4 * truck.speed).contains(&ahead) || short <= 0.0 {
            return;
        }
        p.gaze = Some(truck.to_world(Vec3::new(-0.4, 1.7, -2.4)));
        Vec3::X * side * (1.9 * dt).min(short)
    } else {
        return;
    };
    p.shift(world, (truck.rot * by).xz());
}
