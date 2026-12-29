// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Children cannot leave a rover alone. One that stands parked where a
//! child can see it gets a face in its lens; the moment it moves, the
//! child is gone, and back again when it has settled. One that goes by
//! gets raced for half a block, until something else is more interesting.
//!
//! None of it is for the driver. It is what a small person does about a
//! small machine, whoever is at its controls.

use super::*;
use crate::game::events::PeopleEvent::Peered;

/// How far off a parked rover catches their eye, m.
pub const SEE: f32 = 22.0;
/// How long it has to stand, arm at rest, before it is worth going over to, s.
pub const SETTLED: f32 = 4.0;
/// How long a face in the lens stays funny, s.
pub const LOOK: f32 = 10.0;
/// Half a block, m.
pub const BLOCK: f32 = 38.0;
/// How far in front of the lens their feet go, m. Down on all fours, the
/// face ends up a hand's breadth from the glass.
const OFF: f32 = 0.8;

/// On their feet and going somewhere fast: quick enough to dodge.
pub(super) fn afoot(p: &Resident) -> bool {
    matches!(p.doing, Doing::ToPeer | Doing::Racing(_))
}

/// Taken up with a rover, wherever they have got to with it.
pub(super) fn after_rover(p: &Resident) -> bool {
    matches!(p.doing, Doing::ToPeer | Doing::Peering(_) | Doing::Racing(_))
}

/// The lens of a rover's camera, out in the world.
pub fn lens(rover: &Rover) -> Vec3 {
    rover.pos + rover.rot * rover.spec.lens()
}

/// Where a child plants their feet to look into it. There is room in front
/// of it for three, if two of them squeeze in from the sides.
fn before(rover: &Rover, lane: i8) -> Vec2 {
    let fwd = rover.forward().xz().normalize_or_zero();
    let turn = lane as f32 * 0.85;
    lens(rover).xz() + (fwd * turn.cos() + fwd.perp() * turn.sin()) * OFF
}

/// Dry ground all the way: nobody wades out to a rover in a ford.
fn dry(world: &World, from: Vec2, to: Vec2) -> bool {
    let steps = (from.distance(to) / 1.5).ceil().max(1.0) as usize;
    (0..=steps).all(|k| {
        let p = from.lerp(to, k as f32 / steps as f32);
        world.ground(p.x, p.y).water.is_none()
    })
}

fn passing(pace: f32) -> bool {
    (1.2..5.5).contains(&pace)
}

/// Is a rover worth dropping everything for? `busy` is anything that
/// comes first: a parcel of theirs on its rack, something to give it.
/// `taken` is where others already are round it.
pub(super) fn notice(p: &mut Resident, a: &Around, busy: bool, taken: &mut Vec<i8>, dt: f32) {
    p.keen = (p.keen - dt).max(0.0);
    let r = &*a.rover;
    let near = r.pos.xz().distance(p.at());
    let level = (r.pos.y - p.pos.y).abs() < 4.0;
    let fit = !r.tipped() && !r.flooded && a.over == 0.0;
    let pace = r.vel.length();
    let quiet = fit && level && near < SEE && pace < 0.3 && !a.arm.busy();
    p.parked = if quiet { p.parked + dt } else { 0.0 };
    if busy || !p.free() || p.job.is_some() || p.sheltering || p.keen > 0.0 || !fit || !level {
        return;
    }
    let Some(lane) = [0, 1, -1].into_iter().find(|l| !taken.contains(l)) else {
        return;
    };
    if p.parked > SETTLED && near > 1.0 && dry(a.world, p.at(), before(r, lane)) {
        p.lane = lane;
        taken.push(lane);
        p.doing = Doing::ToPeer;
        p.on_way = 0.0;
    } else if passing(pace) && near < 9.0 {
        p.lane = lane;
        taken.push(lane);
        p.doing = Doing::Racing(0.0);
        p.raced = 0.0;
    }
}

/// One step of whatever the rover has them doing. Returns how far down
/// they are.
pub(super) fn step(p: &mut Resident, me: usize, a: &mut Around, dt: f32, events: &mut Vec<Event>) -> f32 {
    let r = &*a.rover;
    let rover_at = r.pos.xz();
    let near = rover_at.distance(p.at());
    let pace = r.vel.length();
    let fit = !r.tipped() && !r.flooded && (r.pos.y - p.pos.y).abs() < 4.0;
    let glass = lens(r);
    p.target = None;
    p.gaze = Some(glass);
    match p.doing {
        Doing::ToPeer => {
            p.on_way += dt;
            p.hurry = 3.0;
            let fwd = r.forward().xz().normalize_or_zero();
            let stand = before(r, p.lane);
            if !fit || near > SEE + 8.0 {
                p.doing = Doing::Pause(0.0);
            } else if pace > 0.6 {
                // It is off. After it, if it is not going too fast to catch.
                if passing(pace) && near < 9.0 {
                    p.doing = Doing::Racing(0.0);
                    p.raced = 0.0;
                } else {
                    p.doing = Doing::Pause(0.0);
                }
            } else if p.on_way > 16.0 || !dry(a.world, p.at(), stand) {
                // No getting round to the front of it. Something else, then.
                p.keen = 30.0;
                p.doing = Doing::Pause(0.0);
            } else {
                // Round to the nose, and not through the machine.
                let me_from = p.at() - rover_at;
                let across = Vec2::new(-fwd.y, fwd.x);
                let side = if me_from.dot(across) < 0.0 { -1.0 } else { 1.0 };
                let round = rover_at + across * side * (p.radius() + 0.75) + fwd * 0.35;
                if me_from.dot(fwd) < 0.2 {
                    p.walk(a.world, round, 0.15, dt);
                } else if p.walk(a.world, stand, 0.15, dt) && p.turn(heading_to(glass.xz() - p.at()), dt).abs() < 0.25 {
                    p.doing = Doing::Peering(0.0);
                }
            }
            0.0
        }
        Doing::Peering(t) => {
            p.speed = 0.0;
            p.turn(heading_to(glass.xz() - p.at()), dt);
            // Its lamps in their face are as good as a shove.
            let mut flashed = false;
            if let Some((gesture, serial)) = a.gesture.filter(|&(_, serial)| serial != p.gestured) {
                p.gestured = serial;
                match gesture {
                    Gesture::Flash => flashed = true,
                    // It wiggled at them. A hand up for that.
                    Gesture::Wiggle | Gesture::Nod => p.wave = 1.8,
                }
            }
            if !fit || pace > 0.22 || a.arm.busy() || flashed || near > OFF + 1.2 {
                p.doing = Doing::Scattering(0.0);
                // A rover that only moved is fair game again in a moment. One
                // with its arm going is at work: stand back and watch a while.
                p.keen = if a.arm.busy() { 45.0 } else { 7.0 };
            } else if t > LOOK {
                // Seen enough. Up, a wave for it, and off.
                p.keen = 120.0;
                p.doing = Doing::Thanking(0.0);
            } else {
                if t < 2.0 && t + dt >= 2.0 {
                    if !p.met {
                        p.met = true;
                        p.greeted = a.clock;
                        events.push(Event::People(Met(me)));
                    }
                    events.push(Event::People(Peered(me)));
                }
                p.doing = Doing::Peering(t + dt);
            }
            1.0
        }
        Doing::Scattering(t) => {
            p.hurry = 3.6;
            let away = (p.at() - rover_at).normalize_or(-dir(p.heading));
            if t < 1.3 && dry(a.world, p.at(), p.at() + away * 2.0) {
                p.walk(a.world, p.at() + away * 4.0, 0.2, dt);
                p.doing = Doing::Scattering(t + dt);
            } else {
                // Far enough. Turn round and see what it does next.
                p.speed = (p.speed - 8.0 * dt).max(0.0);
                p.doing = if p.turn(heading_to(rover_at - p.at()), dt).abs() < 0.3 || t > 3.0 { Doing::Pause(0.0) } else { Doing::Scattering(t + dt) };
            }
            0.0
        }
        Doing::Racing(t) => {
            p.hurry = 4.0;
            let fwd = r.forward().xz().normalize_or_zero() * r.speed().signum();
            let across = Vec2::new(-fwd.y, fwd.x);
            let side = if (p.at() - rover_at).dot(across) < 0.0 { -1.0 } else { 1.0 };
            // Level with its nose and well clear of its wheels, or strung out
            // after whoever is.
            let beside = rover_at + across * side * 1.5 + fwd * (1.3 - 1.1 * p.lane.rem_euclid(3) as f32);
            let from = p.stride;
            if pace < 0.4 {
                // It stopped. So do they, to see why.
                p.doing = Doing::Pause(0.0);
            } else if !fit || near > 13.0 || p.raced > BLOCK || t > 25.0 || !dry(a.world, p.at(), beside) {
                // Left behind, or something else is more interesting now.
                p.keen = 60.0;
                p.wave = 1.6;
                p.doing = Doing::Pause(0.0);
            } else {
                p.walk(a.world, beside, 0.3, dt);
                p.doing = Doing::Racing(t + dt);
            }
            p.raced += p.stride - from;
            0.0
        }
        _ => 0.0,
    }
}
