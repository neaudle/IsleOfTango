// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A rover with an empty sled on its hook is an invitation. A child who
//! sees one standing runs over, sits down in it and waits to be pulled.
//!
//! Aboard, they are a load like any other, and a heavy one for a machine
//! that size: the rope feels all of them. What keeps them on is only what
//! they are sat on. Taken round a bend too hard, tipped too far or stopped
//! dead, they go off the side of it and come running back for more.
//!
//! There is often somewhere they would like to go, and they point the way.
//! Nobody has to take them there. They hop off wherever it stops.

use super::*;
use crate::cargo::ItemKind;
use crate::game::events::PeopleEvent::{Lifted, Sledged, Spilled, Urged};
use crate::rover::GRAVITY;

/// Seconds a rover has to stand with a sled on before they make a run for it.
const SETTLED: f32 = 1.2;
/// How far off centre they sit on the deck, towards the back of it, m.
const BACK: f32 = 0.17;
/// Seconds it takes to step over the side and sit down.
pub const SEATED: f32 = 0.8;
/// The pull across the sled they can sit through, as a share of their own
/// weight, and the pull along it, where there is a board to brace against.
const HOLD: Vec2 = Vec2::new(0.36, 0.7);
/// A change of speed this sudden has them off whatever they hold on to, m/s.
const JOLT: f32 = 1.7;
/// Slower than this is not moving, m/s. The low gear pulls them at 0.24.
const STILL: f32 = 0.1;
/// Seconds they let it struggle with them on a hill before they get down.
const STUCK: f32 = 2.5;
/// Less far than this was not a ride, m.
const RIDE: f32 = 25.0;
/// Nearer than this they can walk; further is too far from supper, m.
const JAUNT: std::ops::Range<f32> = 90.0..900.0;
/// Nobody asks to be taken sledging further uphill than this, m.
const UP: f32 = 5.0;
/// Close enough to where they were going, m.
const THERE: f32 = 45.0;

/// Somebody's seat on a sled, and how it is treating them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ride {
    /// Which sled, by its place in the list of things.
    pub sled: usize,
    /// Where they would like to go: which place, and where that is.
    pub fare: Option<(usize, Vec2)>,
    /// Metres pulled so far.
    pub went: f32,
    /// What pushes them about, across and along the sled, as a share of
    /// their weight.
    pub sway: Vec2,
    /// How near they are to coming off, 0 sat square .. 1 gone.
    pub slip: f32,
    /// How fast they are being pulled, m/s.
    pub pace: f32,
    /// Seconds stood still, and until they next point or wave it on.
    stood: f32,
    nag: f32,
    /// Seconds the rover has been pulling and getting nowhere.
    strain: f32,
    /// They have pointed it out once.
    said: bool,
    vel: Vec3,
    push: Vec3,
}

impl Resident {
    /// The seat they have on a sled, once they are in it.
    pub fn ride(&self) -> Option<&Ride> {
        self.ride.as_ref().filter(|_| matches!(self.doing, Doing::Sledding(_)))
    }
}

/// Where they sit, on the sled's deck, in its own frame.
pub fn seat(sled: &Item) -> Vec3 {
    Vec3::new(0.0, sled.half.y, BACK)
}

/// A sled somebody could sit on: right way up, dry, with nothing on it.
fn vacant(items: &[Item], i: usize) -> bool {
    let s = &items[i];
    let bare = |(k, it): (usize, &Item)| {
        let q = s.rot.inverse() * (it.pos - s.pos);
        k == i || it.carried || q.x.abs() > s.half.x || q.z.abs() > s.half.z || !(0.0..0.5).contains(&q.y)
    };
    s.kind == ItemKind::Sled && !s.carried && (s.rot * Vec3::Y).y > 0.8 && s.sunk == 0.0 && items.iter().enumerate().all(bare)
}

/// Is there a sled to be had? True if they are off to it. `taken` is
/// whether somebody else is on it or on their way.
pub(super) fn notice(p: &mut Resident, a: &Around, taken: bool, dt: f32) -> bool {
    p.sated = (p.sated - dt).max(0.0);
    let idle = p.free() && p.job.is_none() && !p.sheltering && p.trip.is_none();
    let Some(sled) = a.towing.filter(|_| !taken && idle && p.sated == 0.0 && p.parked > SETTLED) else {
        return false;
    };
    if !vacant(a.items, sled) || !young::dry(a.world, p.at(), a.items[sled].pos.xz()) {
        return false;
    }
    p.ride = Some(Ride { sled, fare: None, went: 0.0, sway: Vec2::ZERO, slip: 0.0, pace: 0.0, stood: 0.0, nag: 0.5, strain: 0.0, said: false, vel: Vec3::ZERO, push: Vec3::ZERO });
    p.doing = Doing::ToSled;
    p.on_way = 0.0;
    true
}

/// Somewhere of theirs the rover has not been, near enough for a jaunt.
fn fare(p: &Resident, me: usize, a: &Around) -> Option<(usize, Vec2)> {
    let new = |j: usize| a.found.get(j).is_some_and(Option::is_none);
    crate::island::outings(me)
        .iter()
        .chain(p.outings)
        .filter_map(|name| a.world.place_named(name))
        .map(|j| (j, a.world.places[j].pos))
        .find(|&(j, at)| {
            let climb = a.world.height(at.x, at.y) - p.pos.y;
            new(j) && climb < UP && JAUNT.contains(&at.distance(p.at())) && passage::east(at) == passage::east(p.at())
        })
}

/// Down off the side of it, onto their feet.
fn hop_off(p: &mut Resident, world: &World, sled: &Item, sated: f32) {
    let right = (sled.rot * Vec3::X).xz().normalize_or(Vec2::X);
    let room = sled.half.x + p.radius() + 0.08;
    let beside = |side: f32| sled.pos.xz() + right * side * room;
    let at = [1.0, -1.0].into_iter().map(beside).find(|&at| p.can_stand(world, at)).unwrap_or(sled.pos.xz());
    p.pos = Vec3::new(at.x, world.height(at.x, at.y), at.y);
    p.shift(world, Vec2::ZERO);
    p.ride = None;
    p.point = None;
    p.sated = sated;
    p.keen = p.keen.max(20.0);
    p.doing = Doing::Thanking(0.0);
}

/// One step of getting to it or being on it. `due` is whether their day
/// wants them home. Returns how far down they are.
pub(super) fn step(p: &mut Resident, me: usize, a: &mut Around, due: bool, dt: f32, events: &mut Vec<Event>) -> f32 {
    let Some(ride) = p.ride.filter(|r| a.items.get(r.sled).is_some_and(|it| it.kind == ItemKind::Sled)) else {
        p.ride = None;
        p.doing = Doing::Pause(0.0);
        return 0.0;
    };
    let sled = a.items[ride.sled].clone();
    p.target = None;
    match p.doing {
        Doing::ToSled => run_for(p, me, a, ride, &sled, dt),
        Doing::Sledding(t) => sit(p, me, a, ride, &sled, t, due, dt, events),
        _ => {}
    }
    0.0
}

fn run_for(p: &mut Resident, me: usize, a: &Around, mut ride: Ride, sled: &Item, dt: f32) {
    p.on_way += dt;
    p.hurry = 3.0;
    p.gaze = Some(sled.pos);
    let q = sled.rot.inverse() * (p.pos - sled.pos);
    let side = if q.x < 0.0 { -1.0 } else { 1.0 };
    let beside = |x: f32, z: f32| (sled.pos + sled.rot * Vec3::new(side * x, 0.0, z)).xz();
    if a.towing != Some(ride.sled) || !vacant(a.items, ride.sled) || sled.vel.length() > 0.6 || p.on_way > 16.0 {
        // Gone without them, or somebody has put a crate in it.
        p.ride = None;
        p.sated = 4.0;
        p.doing = Doing::Pause(0.0);
    } else if q.z < -0.5 && q.x.abs() < 1.0 {
        // Round the rover, not over it.
        p.walk(a.world, beside(1.25, q.z + 0.6), 0.1, dt);
    } else if p.walk(a.world, beside(sled.half.x + p.radius() + 0.05, BACK), 0.12, dt) {
        ride.fare = fare(p, me, a);
        ride.vel = sled.vel;
        p.ride = Some(ride);
        p.speed = 0.0;
        p.doing = Doing::Sledding(0.0);
    }
}

#[allow(clippy::too_many_arguments)]
fn sit(p: &mut Resident, me: usize, a: &Around, mut ride: Ride, sled: &Item, t: f32, due: bool, dt: f32, events: &mut Vec<Event>) {
    // Over the side and down; from then on they go where it goes.
    let to = sled.pos + sled.rot * seat(sled);
    let turn = wrap(heading_to((sled.rot * Vec3::NEG_Z).xz()) - p.heading);
    let seated = t > SEATED;
    p.pos = if seated { to } else { p.pos.lerp(to, 1.0 - (-(5.0 + 40.0 * t) * dt).exp()) };
    p.heading = wrap(p.heading + if seated { turn } else { turn.clamp(-6.0 * dt, 6.0 * dt) });
    p.speed = 0.0;

    // What the seat is doing to them.
    let gained = sled.vel - ride.vel;
    ride.vel = sled.vel;
    ride.push = ride.push.lerp((gained / dt).clamp_length_max(30.0), 1.0 - (-dt / 0.12).exp());
    let felt = sled.rot.inverse() * (ride.push + Vec3::Y * GRAVITY);
    ride.sway = -Vec2::new(felt.x, felt.z) / felt.y.max(0.35 * GRAVITY);
    let over = (ride.sway.abs() / HOLD).max_element();
    let slides = if over > 1.0 { 1.0 + 3.0 * (over - 1.0) } else { -0.8 };
    ride.slip = (ride.slip + slides * dt).clamp(0.0, 1.0);
    ride.pace = sled.vel.length();
    ride.went += ride.pace * dt;
    ride.stood = if ride.pace < STILL { ride.stood + dt } else { 0.0 };
    ride.strain = if ride.stood > 0.0 && a.rover.throttle.abs() > 0.4 { ride.strain + dt } else { 0.0 };
    ride.nag -= dt;
    p.doing = Doing::Sledding(t + dt);

    let there = ride.fare.filter(|(_, at)| at.distance(p.at()) < THERE);
    let rode = ride.went > RIDE;
    let wet = a.world.water_level(sled.pos.x, sled.pos.z) > sled.pos.y + 0.12;
    let gone = ride.slip >= 1.0 || (sled.rot * Vec3::Y).y < 0.55 || gained.length() > JOLT || wet;
    if seated && gone || sled.carried {
        // Out they go, the way they were being pushed.
        let out = (sled.rot * Vec3::new(ride.sway.x, 0.0, ride.sway.y)).clamp_length_max(1.0);
        events.push(Event::People(Spilled(me)));
        // Not how they meant to arrive, but that is where they were going.
        if let Some((place, _)) = there.filter(|_| rode) {
            events.push(Event::People(Lifted(me, place)));
        }
        p.ride = None;
        // Straight back for another go.
        p.sated = 2.0;
        balance::tumble(p, a.world, sled.vel + out * 1.1 + Vec3::Y * 0.7, balance::Culprit::Thing(sled.pos));
        return;
    }

    // Eyes on where it is going, or on the machine that is not going yet.
    p.gaze = Some(if ride.pace > 0.6 { sled.pos + sled.rot * Vec3::new(0.0, 0.5, -6.0) } else { a.rover.pos + Vec3::Y * 0.2 });
    if ride.nag <= 0.0 && seated {
        ride.nag = 7.0;
        match ride.fare {
            Some((place, at)) => {
                p.point = Some(Vec3::new(at.x, a.world.height(at.x, at.y) + 1.0, at.y));
                p.pointed = 0.0;
                if !ride.said {
                    ride.said = true;
                    events.push(Event::People(Urged(me, place)));
                }
            }
            None if ride.stood > 0.0 => p.wave = 1.6,
            None => {}
        }
    }
    p.pointed += dt;
    if let Some(at) = p.point {
        p.gaze = Some(at);
        if p.pointed > POINT {
            p.point = None;
        }
    }
    p.ride = Some(ride);

    // Pulling for all it is worth, and going nowhere: that is them. They get
    // down and go up beside it until it stops for them again.
    if seated && ride.strain > STUCK {
        hop_off(p, a.world, sled, 6.0);
        p.keen = 0.0;
        p.doing = Doing::Pause(0.0);
        return;
    }

    // How long they sit there once it has stopped.
    let patience = if there.is_some() {
        0.8
    } else if due || p.sheltering || a.towing != Some(ride.sled) {
        1.0
    } else if rode && ride.fare.is_none() {
        3.5
    } else {
        24.0
    };
    if seated && ride.stood > patience {
        if rode {
            events.push(Event::People(there.map_or(Sledged(me), |(place, _)| Lifted(me, place))));
        }
        hop_off(p, a.world, sled, if rode { 45.0 } else { 90.0 });
    }
}

/// A sled weighs what it is made of and whoever is on it.
pub(super) fn weigh(people: &[Resident], items: &mut [Item]) {
    for (i, it) in items.iter_mut().enumerate().filter(|(_, it)| it.kind == ItemKind::Sled) {
        let aboard = people.iter().filter(|p| p.ride().is_some_and(|r| r.sled == i));
        it.mass = it.kind.build().1 + aboard.map(|p| balance::mass(&p.build)).sum::<f32>();
    }
}
