// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Taking the ferry. Anybody whose day has them on the other island goes by
//! the boat, as a rover does: down to the shelter by the slip, on when the
//! ramp is down, a place by the rail for the crossing, and off at the other
//! side. There is nothing to arrange for it. Give somebody a spot across the
//! Narrows and they will set out for it, so start that part of their day in
//! time for the walk and the wait.
//!
//! Somebody who misses the boat waits for the next, if that one still gets
//! them there before they would be coming home again. Nobody is ever left
//! on the wrong side for want of a plan: going home is a journey too.

use super::*;
use crate::ferry::{self, CROSSING, Ferry, SAILINGS, TURNAROUND};
use crate::island::{EAST_SLIP, WEST_SLIP, at_shelter, on_slip};
use crate::truck;

/// Where passengers stand on the deck, in its own frame: along the rail on
/// the side away from the wheelhouse, and then behind and before it. The
/// middle is left for wheels.
const PLACES: [Vec2; 12] = [
    Vec2::new(1.85, 1.0), Vec2::new(1.85, -1.2), Vec2::new(1.85, 3.2), Vec2::new(1.85, -3.4), Vec2::new(-1.85, 3.4), Vec2::new(-1.85, -3.2),
    Vec2::new(1.85, 5.1), Vec2::new(1.85, -5.1), Vec2::new(-1.85, 5.1), Vec2::new(-1.85, -5.1),
    Vec2::new(-1.85, 1.9), Vec2::new(-1.85, -1.6),
];
/// The bench inside a shelter: how far out from the back wall its middle is.
pub(crate) const BENCH_OUT: f32 = 0.62;
/// Where they wait, in the shelter's frame: two on the bench, then on their
/// feet in front of it and to either side.
const WAITS: [Vec2; 6] = [Vec2::new(-0.55, BENCH_OUT + PERCH), Vec2::new(0.55, BENCH_OUT + PERCH), Vec2::new(-1.0, 2.5), Vec2::new(1.0, 2.5), Vec2::new(-2.3, 1.3), Vec2::new(2.3, 1.3)];
/// A ramp this far down can be walked over.
const DOWN: f32 = 0.05;
/// Island minutes in hand that anybody wants before they start for the ramp.
const SPARE: f32 = 4.0;
/// Not worth crossing for less than this long there, island minutes.
const STAY: f32 = 15.0;
/// People ashore this near a slip see a boat off, m.
const QUAY: f32 = 80.0;

/// Somebody's journey over the Narrows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trip {
    /// Which place they have at their shelter or on deck.
    place: usize,
    /// They are going aboard or are aboard, rather than waiting.
    aboard: bool,
    /// Their feet are on the deck.
    on: bool,
    eastward: bool,
    pub(super) spot: Spot,
}

/// Keep the reservation, not the world coordinates of a moving rail.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct Reservation {
    place: usize,
    aboard: bool,
    eastward: bool,
}

impl Trip {
    pub(super) fn reservation(self) -> Reservation {
        Reservation { place: self.place, aboard: self.aboard, eastward: self.eastward }
    }
}

impl Reservation {
    pub(super) fn resume(self, world: &World, ferry: &Ferry, pos: Vec3, population: usize) -> Option<Trip> {
        let deck = world.deck.as_ref()?;
        let Self { place, aboard, eastward } = self;
        if place >= (if aboard { PLACES.len() } else { population }) {
            return None;
        }
        let on = ferry::aboard(deck, pos);
        let spot = if aboard { by_rail(deck, ferry, place) } else { by_slip(!eastward, place) };
        Some(Trip { place, aboard, on, eastward, spot })
    }
}

/// Which island this is: true for the low one in the east.
pub(super) fn east(at: Vec2) -> bool {
    at.x > 4400.0
}

impl Resident {
    /// On the ferry as a passenger.
    pub fn riding(&self) -> bool {
        self.trip.is_some_and(|t| t.aboard && t.on)
    }

    /// Down at one of the slips until the boat comes.
    pub fn waiting_at(&self, side: bool) -> bool {
        self.trip.is_some_and(|t| !t.aboard && t.eastward != side) && matches!(self.doing, Doing::At(_))
    }

    /// Making for the ramp, with a boat to catch.
    pub(super) fn boarding(&self) -> bool {
        self.trip.is_some_and(|t| t.aboard) && self.doing == Doing::Walking
    }

    /// Off to the other island, over there, or on the way back.
    pub fn travelling(&self) -> bool {
        self.station.is_none() && (self.trip.is_some() || east(self.at()) != east(self.door))
    }

    /// What a neighbour would say of somebody who is between islands.
    pub fn passage_line(&self) -> Option<String> {
        if let Some(line) = self.lift_line() {
            return Some(line);
        }
        let trip = self.trip?;
        let there = self.doing != Doing::Walking;
        let to = match trip.eastward {
            e if e == east(self.door) => "home",
            true => EAST_SLIP,
            false => WEST_SLIP,
        };
        let over = if to == "home" { "home".to_string() } else { format!("over to {to}") };
        Some(match (trip.aboard, trip.on, there) {
            (true, true, _) => format!("riding the ferry {over}"),
            (true, false, _) => format!("going aboard, {over}"),
            (_, _, true) => format!("waiting for the boat {over}"),
            _ => format!("walking down for the boat {over}"),
        })
    }

    /// Where their day has them at this minute, wherever they are now.
    fn due_at(&self, minute: f32) -> Vec2 {
        match self.day.iter().rev().find(|(start, _)| *start <= minute).or(self.day.last()) {
            Some((_, Plan::Round { spots, .. })) if !spots.is_empty() => spots[0].at,
            _ => self.door,
        }
    }

    /// Between one part of their day and the next by the truck, at this
    /// minute: from which stop, and when it goes.
    fn on_the_road(&self, minute: f32) -> Option<(usize, f32)> {
        if self.drives || self.sheltering {
            return None;
        }
        let k = self.day.iter().rposition(|(start, _)| *start <= minute)?;
        let start = self.day[k].0;
        let from = if k == 0 { self.door } else { self.due_at(self.day[k - 1].0) };
        let to = self.due_at(start);
        let (goes, there) = truck::catch(start, from, to, |far| self.on_foot(far))?;
        let sooner = there < self.on_foot(from.distance(to));
        (sooner && minute < start + goes + truck::RIDE).then_some((truck::between(from, to)?, start + goes))
    }

    /// Island minutes until their day brings them back to their own side.
    fn away_for(&self, minute: f32) -> f32 {
        let home = east(self.door);
        let back = self.day.iter().filter(|(start, _)| east(self.due_at(*start)) == home);
        back.map(|(start, _)| (start - minute).rem_euclid(1440.0)).filter(|d| *d > 0.0).fold(1440.0, f32::min)
    }

    /// Would the next boat they can be down for get them over in time to
    /// be any use?
    fn worth_going(&self, minute: f32, walk: f32) -> bool {
        let sails = ferry::next_from(east(self.door), minute + walk);
        let wait = walk + (sails - minute - walk).rem_euclid(1440.0);
        wait + CROSSING + STAY < self.away_for(minute)
    }
}

/// The place by the rail with this number, and which way somebody there is
/// looking: back at the shore they left, out to sea, then at where they are going.
fn by_rail(deck: &crate::world::Deck, ferry: &Ferry, k: usize) -> Spot {
    let place = PLACES[k];
    let on = deck.axis() * if ferry.eastbound { 1.0 } else { -1.0 };
    let out = (deck.to_world(place) - deck.to_world(Vec2::new(0.0, place.y))).normalize_or_zero();
    let made = if ferry.eastbound { ferry.across } else { 1.0 - ferry.across };
    let look = match made {
        _ if ferry.berth.is_some() => out,
        m if m < 0.12 => out - on * 1.6,
        m if m < 0.72 => out + on * 0.3,
        _ => out * 0.7 + on * 1.6,
    };
    Spot { at: deck.to_world(place), face: heading_to(look), act: Act::Stand }
}

fn by_slip(e: bool, k: usize) -> Spot {
    // When the shelter fills, queue in rows outside its open front.
    let wait = WAITS.get(k).copied().unwrap_or_else(|| {
        let n = k - WAITS.len();
        Vec2::new((n % 4) as f32 * 1.3 - 1.95, 3.9 + (n / 4) as f32 * 1.3)
    });
    let at = at_shelter(e, wait);
    if k < 2 {
        let out = at_shelter(e, wait + Vec2::Y) - at;
        return Spot { at, face: heading_to(out), act: Act::Sit };
    }
    Spot { at, face: heading_to(on_slip(e, 0.0, 0.0) - at), act: Act::Stand }
}

/// The foot of the ramp, on the slip, wherever the boat is.
fn foot(e: bool) -> Vec2 {
    on_slip(e, 1.6, 1.3)
}

/// Each shelter has its own queue. Only people actually boarding or
/// riding need a place on deck. A full boat leaves the next person ashore.
fn reserve(people: &[Resident], i: usize, deck: &crate::world::Deck, ferry: &Ferry, board: bool, eastward: bool, on: bool) -> Trip {
    let was = people[i].trip;
    let free = |aboard: bool, k: usize| {
        people.iter().all(|p| p.trip.is_none_or(|t| t.aboard != aboard || t.place != k || (!aboard && t.eastward != eastward)))
    };
    if board {
        let place = was.filter(|t| t.aboard).map(|t| t.place).or_else(|| (0..PLACES.len()).find(|&k| free(true, k)));
        if let Some(place) = place {
            return Trip { place, aboard: true, on, eastward, spot: by_rail(deck, ferry, place) };
        }
    }
    let place = was.filter(|t| !t.aboard && t.eastward == eastward).map_or_else(
        || (0..=people.len()).find(|&k| free(false, k)).unwrap(),
        |t| t.place,
    );
    Trip { place, aboard: false, on: false, eastward, spot: by_slip(!eastward, place) }
}

/// See who is off to the other island, and how far along they are with it.
pub(super) fn step(people: &mut [Resident], world: &World, clock: f64) {
    let Some(deck) = &world.deck else { return };
    let minute = (clock.rem_euclid(86_400.0) / 60.0) as f32;
    let ferry = Ferry::at(minute);
    let down = ferry.berth.filter(|&b| ferry.ramps[b as usize] < DOWN);
    // With the ramp coming up at a berth it is as good as on its way out.
    let bound = ferry.berth.map_or(ferry.eastbound, |b| if ferry.warning() { !b } else { b });
    // Just away from a slip, or nearly at one: which, if either.
    let made = if ferry.eastbound { ferry.across } else { 1.0 - ferry.across };
    let quay = match made {
        m if ferry.berth.is_none() && (0.0005..0.02).contains(&m) => Some(!ferry.eastbound),
        m if ferry.berth.is_none() && (0.98..0.9995).contains(&m) => Some(ferry.eastbound),
        _ => None,
    };
    let slip = quay.map(|e| on_slip(e, 0.0, 0.0));
    let ashore = |p: &Resident| slip.is_some_and(|s| p.free() && !p.riding() && p.station.is_none() && p.at().distance(s) < QUAY);
    let hailing = quay.is_some() && people.iter().any(Resident::riding) && people.iter().any(ashore);
    for i in 0..people.len() {
        let p = &people[i];
        if p.turn.lives == 0.0 || p.station.is_some() || matches!(p.doing, Doing::Rowing | Doing::Sledding(_)) || p.with_truck() {
            continue;
        }
        let at = if p.outdoors() { p.at() } else { p.threshold() };
        let on = p.outdoors() && ferry::aboard(deck, p.pos);
        let (here, home, was) = (east(at), east(p.door), p.trip);
        // Rain keeps people in, but turns nobody back.
        let goal = if p.sheltering && !p.called_out && !p.travelling() { home } else { east(p.due_at(minute)) };
        let going = was.is_some_and(|t| t.aboard);
        let next = if on && down.is_none() {
            // Whatever they came aboard for, they are on their way now.
            Some((true, bound))
        } else if goal == here {
            None
        } else if here == home && !going && !p.worth_going(minute, p.reach(minute, at, foot(here))) {
            None
        } else {
            let in_time = down == Some(here) && (going || ferry.leaves_in > p.reach(minute, at, deck.to_world(PLACES[0])) + SPARE);
            Some((in_time, !here))
        };
        let next = next.map(|(aboard, eastward)| reserve(people, i, deck, &ferry, aboard, eastward, on));
        let hail = if hailing && (people[i].riding() || ashore(&people[i])) { quay } else { None };
        let p = &mut people[i];
        if going && !on && next.is_none_or(|t| !t.aboard) {
            // There it goes.
            p.shrug = 1.9;
        }
        p.trip = next;
        p.hail = hail.map(|e| {
            let to = if on { at_shelter(e, Vec2::new(0.0, 2.0)) } else { deck.centre() };
            Vec3::new(to.x, deck.height + 1.5, to.y)
        });
        if p.hail.is_some() && p.free() {
            p.wave = p.wave.max(0.5);
        }
    }
}

/// A way on foot that may start or finish on the ferry's deck. Between the
/// deck and the shore there is only the ramp.
pub(super) fn way(p: &Resident, world: &World, to: Vec2) -> Vec<Vec2> {
    let from = p.at();
    let Some(deck) = &world.deck else {
        return path(world, from, to, p.radius());
    };
    match (deck.covers(from), deck.covers(to)) {
        // The deck brings the place along with them: once there, they are there.
        (true, true) if from.distance(to) < 0.15 => Vec::new(),
        (true, true) => vec![to],
        (true, false) => {
            let ramp = foot(deck.along() > 0.5 * deck.run());
            let mut all = vec![ramp];
            all.extend(path(world, ramp, to, p.radius()));
            all
        }
        (false, true) => {
            let mut all = path(world, from, foot(east(from)), p.radius());
            all.push(to);
            all
        }
        (false, false) => path(world, from, to, p.radius()),
    }
}

/// Keep somebody on the deck inside its bulwarks and its raised ramps.
pub(super) fn rail(world: &World, from: Vec3, to: Vec2) -> Vec2 {
    let Some(deck) = world.deck.as_ref().filter(|d| ferry::aboard(d, from)) else {
        return to;
    };
    let (was, l) = (deck.local(from.xz()).abs(), deck.local(to));
    let room = (deck.half - Vec2::new(0.5, 0.6)).max(was);
    let y = if deck.gate(l.y > 0.0) > DOWN { l.y.clamp(-room.y, room.y) } else { l.y };
    let kept = Vec2::new(l.x.clamp(-room.x, room.x), y);
    if kept == l { to } else { deck.to_world(kept) }
}

/// Where a day of boats has somebody.
enum Leg {
    /// On this side, and down by the slip for a boat from this minute.
    Ashore(bool, Option<f32>),
    /// On the water until this minute, and bound east or not.
    Afloat(f32, bool),
}

fn passage_side(leg: &Leg) -> bool {
    match *leg {
        Leg::Ashore(side, _) => side,
        Leg::Afloat(_, eastward) => eastward,
    }
}

/// Put everybody whose day crosses the water where it would have got them to
/// by now: waiting, on the deck, or arrived.
pub(super) fn settle(people: &mut [Resident], world: &World, minute: f32) {
    for p in people.iter_mut() {
        p.trip = None;
        p.lift = None;
        p.hail = None;
        if p.station.is_none() {
            p.pos = Vec3::new(p.door.x, 0.0, p.door.y);
        }
    }
    let Some(deck) = &world.deck else { return };
    let ferry = Ferry::at(minute);
    let mut rows = [0, 0];
    for i in 0..people.len() {
        let p = &people[i];
        let home = east(p.door);
        if p.station.is_some() || p.day.iter().all(|(start, _)| east(p.due_at(*start)) == home) {
            // No boats for them, but there may be the truck.
            if let Some((stop, goes)) = p.on_the_road(minute) {
                let place = rows[stop];
                rows[stop] += 1;
                people[i].settle_lift(place, stop, minute >= goes);
            }
            continue;
        }
        let mut leg = Leg::Ashore(home, None);
        let mut from = p.door;
        // The last time any of it was by the truck: from which stop, when
        // it left and when they would be there by it.
        let mut ride: Option<(usize, f32, f32)> = None;
        let by_truck = |m: f32, from: Vec2, to: Vec2| {
            let (goes, there) = truck::catch(m, from, to, |far| p.on_foot(far)).filter(|_| !p.drives)?;
            (there < p.on_foot(from.distance(to))).then_some((truck::between(from, to)?, m + goes, m + there))
        };
        for m in 0..=minute as u32 {
            let m = m as f32;
            let goal = east(p.due_at(m));
            leg = match leg {
                Leg::Afloat(lands, to) if m >= lands => {
                    if goal == to {
                        ride = by_truck(m, on_slip(to, 0.0, 0.0), p.due_at(m));
                    }
                    Leg::Ashore(to, None)
                }
                Leg::Ashore(side, _) if side == goal => {
                    from = p.due_at(m);
                    Leg::Ashore(side, None)
                }
                Leg::Ashore(side, ready) => {
                    let start = if east(from) == side { from } else { on_slip(side, 0.0, 0.0) };
                    let ready = ready.or_else(|| {
                        let walk = p.reach(m, start, foot(side));
                        let goes = side != home || p.worth_going(m, walk);
                        if goes {
                            ride = by_truck(m, start, foot(side));
                        }
                        goes.then_some(m + walk)
                    });
                    let sails = SAILINGS.iter().any(|w| w + if side { TURNAROUND } else { 0.0 } == m);
                    if sails && ready.is_some_and(|r| r <= m) { Leg::Afloat(m + CROSSING, !side) } else { Leg::Ashore(side, ready) }
                }
                afloat => afloat,
            };
        }
        // Between the slip and the village they are on the truck, or stood
        // waiting for it. Off it again, the walk is neither here nor there.
        let riding = ride.filter(|&(_, goes, _)| matches!(leg, Leg::Ashore(false, _)) && minute < goes + truck::RIDE);
        if let Some((stop, goes, _)) = riding.filter(|_| !(p.sheltering && home == passage_side(&leg))) {
            let place = rows[stop];
            rows[stop] += 1;
            people[i].settle_lift(place, stop, minute >= goes);
        }
        let p = &people[i];
        let (aboard, side) = match leg {
            Leg::Afloat(..) => (true, None),
            // The rain has kept them in, or they are where they should be.
            Leg::Ashore(side, None) if side == home => continue,
            Leg::Ashore(side, Some(ready)) => (ready <= minute && ferry.berth == Some(side), Some(side)),
            Leg::Ashore(_, None) => {
                let at = p.due_at(minute);
                people[i].pos = Vec3::new(at.x, 0.0, at.y);
                continue;
            }
        };
        if p.sheltering && side == Some(home) {
            continue;
        }
        let eastward = side.map_or(ferry.eastbound, |s| !s);
        people[i].trip = Some(reserve(people, i, deck, &ferry, aboard, eastward, aboard));
    }
}
