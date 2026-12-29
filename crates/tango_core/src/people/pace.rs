// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How often each of them gets a turn. Wheels and springs need 240 steps a
//! second; somebody walking home does not. Anybody a rover could touch, or
//! who has their hands on something, lives every step of it. Everybody else
//! lets [`EVERY`] steps go by and then lives them all at once, a few people
//! on each step so that no one step has the whole island to do.
//!
//! It is the same life at either rate, and who is watching has no say in
//! it. Between turns the window carries them on along the way they were
//! going ([`Resident::now`]), so nobody is seen to move in jerks.

use super::*;
use crate::rover::STEP;

/// Steps from one turn to the next, for somebody nothing is touching.
pub const EVERY: u32 = 8;
const BEAT: f32 = EVERY as f32 * STEP;
/// A rover this near could be against them before their next turn, m, over
/// and above how far it goes in the time.
const TOUCH: f32 = 3.5;

/// Seconds a picture of somebody takes to come most of the way back to them,
/// when their turn did not go as it looked like going.
const EASE: f32 = 0.06;
/// Further off than this and they did not walk there, m.
const SLIP: f32 = 0.4;

/// Where somebody has got to, as far as a picture of them is concerned.
/// The same five as rates say how each is changing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bearing {
    pub pos: Vec3,
    pub heading: f32,
    pub stride: f32,
    pub crouch: f32,
    pub seat: f32,
}

/// Whose turn it is, and how much each of them has to catch up on.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Turn {
    /// Seconds gone by that they have not lived yet.
    owed: f32,
    /// Seconds they live in this step: none, if it is not their turn.
    pub(super) lives: f32,
    from: Bearing,
    going: Bearing,
    /// Where the picture had them when their turn came round, and how far
    /// out that was: a corner brushed against shoves them a hand's breadth.
    seen: Vec3,
    slip: Vec3,
}

impl Resident {
    fn bearing(&self) -> Bearing {
        Bearing { pos: self.pos, heading: self.heading, stride: self.stride, crouch: self.crouch, seat: self.seat }
    }

    /// Where they are this instant, `more` seconds after the last step.
    pub fn now(&self, more: f32) -> Bearing {
        let (at, go, t) = (self.bearing(), self.turn.going, self.turn.owed + more);
        Bearing {
            pos: at.pos + go.pos * t + self.turn.slip * (-t / EASE).exp(),
            heading: at.heading + go.heading * t,
            stride: at.stride + go.stride * t,
            crouch: (at.crouch + go.crouch * t).clamp(0.0, 1.0),
            seat: (at.seat + go.seat * t).clamp(0.0, 1.0),
        }
    }
}

/// Moving something other than themselves, or not in charge of themselves:
/// the thing they have hold of goes by the physics, and so must they.
fn hands_on(p: &Resident) -> bool {
    balance::loose(p)
        || p.with_truck()
        || enough::roused(p)
        || matches!(p.doing, Doing::SeeingOff(_))
        || p.carrying.is_some()
        || matches!(p.doing, Doing::ToSled | Doing::Kicking(_) | Doing::Sledding(_) | Doing::Lifting(_) | Doing::Setting(_) | Doing::Choosing(_) | Doing::Fumbling(_) | Doing::Scooping(_) | Doing::Righting(_) | Doing::Gifting(_) | Doing::Charging(_) | Doing::Pushing(_))
}

fn touching(p: &Resident, rover: &Rover) -> bool {
    p.pos.distance_squared(rover.pos) < (TOUCH + 2.0 * BEAT * rover.vel.length()).powi(2)
}

/// Give everybody whose turn it is the time they are owed.
pub(super) fn share(people: &mut [Resident], a: &Around, dt: f32) {
    // Turns go by the clock, so a loaded game shares them out as before.
    let step = (a.clock / (STEP as f64 * crate::game::TIME_RATE)).round() as u64;
    for (i, p) in people.iter_mut().enumerate() {
        p.turn.owed += dt;
        p.turn.seen = p.now(0.0).pos;
        let due = p.turn.owed > BEAT - 0.5 * STEP
            || (step + i as u64).is_multiple_of(EVERY as u64)
            || (p.outdoors() && (hands_on(p) || touching(p, a.rover) || a.bot.as_deref().is_some_and(|b| touching(p, b))));
        p.turn.lives = if due { std::mem::take(&mut p.turn.owed) } else { 0.0 };
        p.turn.from = p.bearing();
    }
}

/// Note how each of them is moving, now that they have had their turn.
pub(super) fn note(people: &mut [Resident]) {
    for p in people.iter_mut().filter(|p| p.turn.lives > 0.0) {
        let (was, now, t) = (p.turn.from, p.bearing(), p.turn.lives);
        let mut pos = (now.pos - was.pos) / t;
        // One step up or down is not the start of a climb.
        if pos.y.abs() > 2.5 {
            pos.y = 0.0;
        }
        // Out of a door or up off the ground is not a way of moving.
        let slip = p.turn.seen - now.pos;
        p.turn.slip = if p.body.is_some() || slip.length() > SLIP { Vec3::ZERO } else { slip };
        p.turn.going = if p.body.is_some() || pos.length() > 9.0 {
            Bearing::default()
        } else {
            Bearing {
                pos,
                heading: (wrap(now.heading - was.heading) / t).clamp(-4.5, 4.5),
                stride: (now.stride - was.stride) / t,
                crouch: ((now.crouch - was.crouch) / t).clamp(-1.6, 1.6),
                seat: ((now.seat - was.seat) / t).clamp(-1.7, 1.7),
            }
        };
    }
}
