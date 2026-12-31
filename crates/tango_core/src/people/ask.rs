// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Asking a rover for something, with hands and no words: how big it is, where it
//! goes and where there was one. Who asks for what, and when, is `asking.rs`.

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
}

/// What they are showing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Beat {
    /// How big and what shape, and how far through that, 0..1.
    Shape(f32),
    Goes,
    Seen,
    /// Nobody has seen one.
    Unknown,
}

/// Seconds from the start at which each begins and ends.
const SHAPE: (f32, f32) = (0.5, 3.1);
const GOES: (f32, f32) = (3.3, 5.3);
const SEEN: (f32, f32) = (5.6, 8.4);
/// With one there already.
const THERE: (f32, f32) = (0.5, 3.0);
/// Seconds of looking to see whether it has got that.
const AFTER: f32 = 1.2;
/// Gone this far off in the middle of it, it is not listening, m.
const LEFT: f32 = 15.0;

impl Plea {
    fn beat(&self, t: f32) -> Option<Beat> {
        let is = |(from, to): (f32, f32)| (from..to).contains(&t);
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
        t > AFTER + if self.brought { THERE.1 } else { SEEN.1 }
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
    p.gaze = Some(way.unwrap_or(face));
    p.turn(heading_to(way.unwrap_or(face).xz() - p.at()), dt * 0.8);
    let next = t + dt;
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
