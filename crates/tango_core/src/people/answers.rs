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
    /// An arm out towards wherever the thing belongs.
    Point,
    /// No idea.
    Shrug,
    /// An arm out at what the rover has just broken, and a look back at it.
    Blame,
    /// A nod, and over they come with their crank pack.
    Charge,
    /// An arm out towards the nearest working charging post: this place.
    Post(usize),
}

/// What anybody beside the rover can tell about it by looking.
#[derive(Clone, Copy, Debug)]
pub struct Plight {
    /// It is running flat, and not on a charger.
    pub flat: bool,
    /// Where the thing aboard goes, if somebody has a use for it.
    pub belongs: Option<Vec3>,
    /// And who that is, if it is anybody in particular.
    pub whose: Option<usize>,
    /// The nearest charging post that works, for a rover running flat.
    pub post: Option<usize>,
}

/// How long an answer keeps them from their work, s.
const ANSWER: f32 = 2.4;
pub(super) const POINT: f32 = 3.6;
/// How long it stays on their face when a rover has broken something of theirs, s.
const CROSS: f32 = 9.0;
/// A rover with less than this in its battery is plainly running flat.
pub const LOW: f32 = 0.3;

/// What all of them between them have to say to the rover in one step.
pub(super) struct Asked {
    /// One crank pack at a time is plenty.
    charging: bool,
}

impl Asked {
    pub(super) fn new(people: &[Resident]) -> Asked {
        Asked {
            charging: people.iter().any(|p| matches!(p.doing, Doing::ToCharge | Doing::Charging(_))),
        }
    }
}

impl Resident {
    /// A nod can travel with a job. Only stop and face the rover when free.
    fn answer(&mut self, me: usize, answer: Answer, events: &mut Vec<Event>) {
        match answer {
            Answer::Wave => self.wave = 1.8,
            Answer::Nod | Answer::Charge => self.nod = 1.4,
            Answer::Shrug => self.shrug = 1.9,
            Answer::Blame => self.cross = CROSS,
            Answer::Point | Answer::Post(_) => {}
        }
        if self.free() {
            self.doing = if answer == Answer::Charge { Doing::ToCharge } else { Doing::Answering(0.0) };
            self.on_way = 0.0;
        }
        events.push(Event::People(Answered(me, answer)));
    }

    /// They saw the rover break something of theirs. An arm out at where it
    /// was. One breakage, one telling.
    pub(crate) fn saw_broken(&mut self, me: usize, at: Vec3, events: &mut Vec<Event>) {
        let telling = self.cross > 0.0;
        self.wave = 0.0;
        if telling {
            self.cross = CROSS;
        } else {
            self.point = self.free().then_some(at);
            self.answer(me, Answer::Blame, events);
        }
    }
}

/// A wave for a rover that comes by, once every few hours.
pub(super) fn greet(p: &mut Resident, clock: f64) {
    if clock - p.greeted <= 3.0 * 3600.0 {
        return;
    }
    p.greeted = clock;
    // None for one that has just run them down.
    if p.cross == 0.0 {
        p.wave = 2.0;
    }
}

/// Take in whatever the rover is saying, and make up their mind about it.
pub(super) fn attend(p: &mut Resident, me: usize, a: &Around, asked: &mut Asked, events: &mut Vec<Event>) {
    // Acknowledge a greeting on the way to or from a handoff. Leave
    // the hands and the route alone, and concentrate during the lift.
    let on_job = matches!(p.doing, Doing::Fetching | Doing::Carrying | Doing::ToRover);
    let near = a.rover.pos.xz().distance(p.at());
    let Some((gesture, serial)) = a.gesture.filter(|&(g, serial)| serial != p.gestured && g.seen(a.rover, p.pos) && (p.free() || (on_job && near < BODY_RANGE))) else {
        return;
    };
    p.gestured = serial;
    let far = near > BODY_RANGE;
    // Hailed from close by, they look the machine over and see what it is after.
    let hailed = gesture != Gesture::Nod && !far && !on_job && p.cross == 0.0;
    let seen = a.plight.filter(|_| hailed).and_then(|s| size_up(p, me, a, s, asked));
    let answer = match gesture {
        _ if seen.is_some() => seen,
        // Still cross. Rocking its way out of the wreckage is no hello either.
        _ if p.cross > 0.0 => None,
        Gesture::Wiggle | Gesture::Flash => Some(if on_job { Answer::Nod } else { Answer::Wave }),
        Gesture::Nod => Some(Answer::Nod),
    };
    match answer {
        // Lamps blinked from down the road: a wave, and back to work.
        Some(Answer::Wave) if far => {
            p.wave = 1.8;
            p.gaze = Some(a.rover.pos + Vec3::Y * 0.15);
            events.push(Event::People(Answered(me, Answer::Wave)));
        }
        Some(answer) => p.answer(me, answer, events),
        None => {}
    }
}

/// What they can do for a rover in this state. None if a hello is all it is after.
fn size_up(p: &mut Resident, me: usize, a: &Around, s: Plight, asked: &mut Asked) -> Option<Answer> {
    // Running flat, and it shows. Whoever has a wound pack brings it over;
    // anybody else knows where the nearest post is.
    if s.flat {
        if p.free() && !p.young && p.cranked != Some(a.today()) && !asked.charging {
            asked.charging = true;
            return Some(Answer::Charge);
        }
        return Some(s.post.map_or(Answer::Shrug, |j| {
            let at = a.world.places[j].pos;
            p.point = Some(Vec3::new(at.x, a.world.height(at.x, at.y) + 1.0, at.y));
            Answer::Post(j)
        }));
    }
    // Their own: they will have it off the rack as soon as it stops.
    if s.whose == Some(me) {
        return None;
    }
    s.belongs.map(|at| {
        p.point = Some(at);
        Answer::Point
    })
}

/// Stood there letting it know: seconds since they turned to it.
pub(super) fn step(p: &mut Resident, rover: &Rover, t: f32, dt: f32) {
    p.speed = 0.0;
    p.target = None;
    p.gaze = Some(rover.pos + Vec3::Y * 0.15);
    let to_rover = rover.pos.xz() - p.at();
    match p.point {
        // Turn to it, look where the arm goes, then back to see it was understood.
        Some(at) if t > 0.4 => {
            p.turn(heading_to(at.xz() - p.at()), dt);
            if t < 1.9 {
                p.gaze = Some(at);
            }
        }
        _ => {
            p.turn(heading_to(to_rover), dt);
        }
    }
    if t > if p.point.is_some() { POINT } else { ANSWER } {
        p.point = None;
        p.doing = Doing::Walking;
    } else {
        p.doing = Doing::Answering(t + dt);
    }
}
