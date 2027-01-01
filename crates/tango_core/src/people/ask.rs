// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Asking a rover for something: how big it is, where it goes and where there was one. This is what
//! their hands do. The words that go with each of them are in `talk.rs`, and who asks for what, and
//! when, in `asking.rs`.

use super::*;
use crate::cargo::ItemKind;

/// What somebody would like fetched.
#[derive(Clone, Copy, Debug, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Plea {
    pub what: ItemKind,
    /// Where it is wanted.
    pub goes: Vec3,
    /// Where they last saw one.
    pub seen: Option<Vec3>,
    /// The rover has one with it: all they have to show is where it goes.
    pub brought: bool,
    /// They want nothing: it is holding this up to them, to see what they make of it (`showing.rs`).
    #[serde(default)]
    pub shown: Option<Shown>,
}

/// Something held up to somebody.
#[derive(Clone, Copy, Debug, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Shown {
    /// Where it is now.
    pub thing: Vec3,
    pub sense: Sense,
}

/// What they make of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Sense {
    /// They know a place for that.
    Goes,
    Funny,
    /// It is a thing. It is not one they can help with.
    NoIdea,
}

/// What they are showing.
#[derive(Clone, Copy, Debug, PartialEq)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Beat {
    /// Nothing yet: having a good look at what they are being shown.
    Look,
    /// How big and what shape, and how far through that, 0..1.
    Shape(f32),
    Goes,
    Seen,
    /// Nobody has seen one.
    Unknown,
}

/// Seconds from the start at which each begins and ends: long enough to read what is said with it.
const SHAPE: (f32, f32) = (0.3, 4.7);
const GOES: (f32, f32) = (4.8, 8.6);
const SEEN: (f32, f32) = (8.8, 12.4);
/// With one there already.
const THERE: (f32, f32) = (0.3, 4.0);
/// Being shown something: a look at it, and then what they think.
const EYES: (f32, f32) = (0.3, 1.8);
const SAYS: (f32, f32) = (1.9, 5.2);
/// Seconds of looking to see whether it has got that.
const AFTER: f32 = 1.2;
/// How far round from the rover they turn to point, and how much of it is left to the arm, radians.
const SIDE_ON: f32 = 0.5;
const ARM: f32 = 0.6;
/// Gone this far off in the middle of it, it is not listening, m.
const LEFT: f32 = 15.0;

impl Plea {
    fn beat(&self, t: f32) -> Option<Beat> {
        let is = |(from, to): (f32, f32)| (from..to).contains(&t);
        if let Some(shown) = self.shown {
            return match shown.sense {
                _ if is(EYES) => Some(Beat::Look),
                Sense::Goes if is(SAYS) => Some(Beat::Goes),
                Sense::NoIdea if is(SAYS) => Some(Beat::Unknown),
                _ => None,
            };
        }
        if self.brought {
            return is(THERE).then_some(Beat::Goes);
        }
        match () {
            _ if is(SHAPE) => Some(Beat::Shape((t - SHAPE.0) / (SHAPE.1 - SHAPE.0))),
            _ if is(GOES) => Some(Beat::Goes),
            _ if is(SEEN) => Some(if self.seen.is_some() { Beat::Seen } else { Beat::Unknown }),
            _ => None,
        }
    }

    fn over(&self, t: f32) -> bool {
        let told = match self.shown {
            Some(_) => SAYS.1,
            None if self.brought => THERE.1,
            None => SEEN.1,
        };
        t > AFTER + told
    }

    /// Where that has them pointing.
    fn points(&self, t: f32) -> Option<Vec3> {
        match self.beat(t)? {
            Beat::Goes => Some(self.goes),
            Beat::Seen => self.seen,
            _ => None,
        }
    }
}

impl Resident {
    /// What they are showing the rover at this moment, if they are asking it for something.
    pub fn beat(&self) -> Option<Beat> {
        let Doing::Asking(t) = self.doing else { return None };
        self.plea?.beat(t)
    }

    pub(super) fn pleads(&self) -> Option<Vec3> {
        let Doing::Asking(t) = self.doing else { return None };
        self.plea?.points(t)
    }

    /// It has stopped for them.
    pub(crate) fn plead(&mut self) {
        self.path.clear();
        (self.target, self.wave, self.speed) = (None, 0.0, 0.0);
        self.doing = Doing::Asking(0.0);
    }

    /// Whether they could stop what they are at and ask.
    pub(crate) fn could_ask(&self) -> bool {
        self.free()
            && self.body.is_none()
            && self.ride.is_none()
            && self.job.is_none()
            && self.carrying.is_none()
            && self.chase.is_none()
            && !self.sheltering
            && self.talk.is_none_or(|t| t.passing())
    }
}

/// One step of showing it.
pub(super) fn step(p: &mut Resident, face: Vec3, t: f32, dt: f32) {
    p.speed = 0.0;
    p.target = None;
    let Some(plea) = p.plea else {
        p.doing = Doing::Walking;
        return;
    };
    if face.distance(p.pos) > LEFT {
        // Well.
        (p.doing, p.plea, p.shrug) = (Doing::Walking, None, 1.9);
        return;
    }
    // Over there, and back to see whether it is following.
    let way = plea.points(t);
    let thing = plea.shown.map(|s| s.thing).filter(|_| plea.beat(t) == Some(Beat::Look));
    p.gaze = Some(way.or(thing).unwrap_or(face));
    let to_rover = heading_to(face.xz() - p.at());
    // Half round from it, with an arm out: any further and the arm is behind them, where the driver cannot see it.
    let round = way.map_or(0.0, |way| {
        let off = wrap(heading_to(way.xz() - p.at()) - to_rover);
        off.signum() * (off.abs() - ARM).clamp(0.0, SIDE_ON)
    });
    p.turn(to_rover + round, dt * 0.8);
    let next = t + dt;
    if plea.shown.is_some_and(|s| s.sense == Sense::Funny) && (t..next).contains(&SAYS.0) {
        p.laugh = applause::LAUGH;
    }
    if plea.beat(t) != Some(Beat::Unknown) && plea.beat(next) == Some(Beat::Unknown) {
        p.shrug = 1.9;
    }
    if plea.points(t).is_some() && plea.points(next).is_none() {
        p.nod = 1.4;
    }
    if plea.over(next) {
        (p.doing, p.plea) = (Doing::Walking, None);
    } else {
        p.doing = Doing::Asking(next);
    }
}
