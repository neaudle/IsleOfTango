// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Answering a rover: what somebody makes of what it says with its body and
//! its lamps, and of the state they see it in, and how they let it know.

use super::*;
use crate::game::events::PeopleEvent::Answered;
use crate::gesture::BODY_RANGE;

/// What somebody does about a rover that hails them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer {
    Wave,
    Nod,
}

/// How long an answer keeps them from their work, s.
const ANSWER: f32 = 2.4;

impl Resident {
    /// A nod can travel with a job. Only stop and face the rover when free.
    fn answer(&mut self, me: usize, answer: Answer, events: &mut Vec<Event>) {
        match answer {
            Answer::Wave => self.wave = 1.8,
            Answer::Nod => self.nod = 1.4,
        }
        if self.free() {
            self.doing = Doing::Answering(0.0);
            self.on_way = 0.0;
        }
        events.push(Event::People(Answered(me, answer)));
    }
}

/// A wave for a rover that comes by, once every few hours.
pub(super) fn greet(p: &mut Resident, clock: f64) {
    if clock - p.greeted <= 3.0 * 3600.0 {
        return;
    }
    p.greeted = clock;
    p.wave = 2.0;
}

/// Take in whatever the rover is saying, and make up their mind about it.
pub(super) fn attend(p: &mut Resident, me: usize, a: &Around, events: &mut Vec<Event>) {
    // Acknowledge a greeting on the way to or from a handoff. Leave
    // the hands and the route alone, and concentrate during the lift.
    let on_job = matches!(p.doing, Doing::Fetching | Doing::Carrying | Doing::ToRover);
    let near = a.rover.pos.xz().distance(p.at());
    let Some((gesture, serial)) = a.gesture.filter(|&(g, serial)| serial != p.gestured && g.seen(a.rover, p.pos) && (p.free() || (on_job && near < BODY_RANGE))) else {
        return;
    };
    p.gestured = serial;
    let far = near > BODY_RANGE;
    let answer = match gesture {
        Gesture::Wiggle | Gesture::Flash if !on_job => Answer::Wave,
        _ => Answer::Nod,
    };
    if far && answer == Answer::Wave {
        p.wave = 1.8;
        p.gaze = Some(a.rover.pos + Vec3::Y * 0.15);
        events.push(Event::People(Answered(me, answer)));
    } else {
        p.answer(me, answer, events);
    }
}

/// Stood there letting it know: seconds since they turned to it.
pub(super) fn step(p: &mut Resident, rover: &Rover, t: f32, dt: f32) {
    p.speed = 0.0;
    p.target = None;
    p.gaze = Some(rover.pos + Vec3::Y * 0.15);
    let to_rover = rover.pos.xz() - p.at();
    p.turn(heading_to(to_rover), dt);
    if t > ANSWER {
        p.doing = Doing::Walking;
    } else {
        p.doing = Doing::Answering(t + dt);
    }
}
