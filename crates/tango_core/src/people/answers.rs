// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Answering a rover: what somebody makes of what it says with its body and
//! its lamps, and of the state they see it in, and how they let it know.

use super::*;
use crate::game::events::PeopleEvent::{Answered, Met};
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
    /// Heard it, and turned the other way. They have not got over it.
    Snub,
    /// An arm out at the hole in their wall, and a look back at the rover.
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
    /// The thing aboard that somebody is still without.
    pub item: Option<usize>,
    /// Where that thing goes, if it is the sort of thing everybody knows.
    pub belongs: Option<Vec3>,
    /// And whose it is to deal with, if everybody knows that too.
    pub whose: Option<usize>,
    /// The nearest charging post that works, for a rover running flat.
    pub post: Option<usize>,
}

/// How long an answer keeps them from their work, s.
const ANSWER: f32 = 2.4;
pub(super) const POINT: f32 = 3.6;
/// How long it stays on their face when a rover has been through their wall, s.
const CROSS: f32 = 9.0;
/// A rover with less than this in its battery is plainly running flat.
pub const LOW: f32 = 0.3;

/// What all of them between them have to say to the rover in one step.
pub(super) struct Asked {
    /// Where each of them is to be found right now, for anybody pointing the way.
    whereabouts: Vec<Vec3>,
    /// Which errand, who pointed, and whereabouts they pointed.
    told: Vec<(usize, usize, Vec2)>,
    /// One crank pack at a time is plenty.
    charging: bool,
}

impl Asked {
    pub(super) fn new(people: &[Resident], a: &Around) -> Asked {
        let whereabouts = |p: &Resident| {
            let step = p.threshold();
            let at = if p.outdoors() { p.pos } else { Vec3::new(step.x, a.world.height(step.x, step.y), step.y) };
            at + Vec3::Y * p.build.height * 0.6
        };
        Asked {
            whereabouts: people.iter().filter(|_| a.plight.is_some()).map(whereabouts).collect(),
            told: Vec::new(),
            charging: people.iter().any(|p| matches!(p.doing, Doing::ToCharge | Doing::Charging(_))),
        }
    }

    /// Whoever was asked about a lost thing, the errand has it from them.
    pub(super) fn note(self, errands: &mut [Errand]) {
        for (e, by, at) in self.told {
            errands[e].told = Some((by, at));
        }
    }
}

impl Resident {
    /// A nod can travel with a job. Only stop and face the rover when free.
    fn answer(&mut self, me: usize, answer: Answer, clock: f64, events: &mut Vec<Event>) {
        match answer {
            Answer::Wave => self.wave = 1.8,
            Answer::Nod | Answer::Charge => self.nod = 1.4,
            Answer::Shrug => self.shrug = 1.9,
            Answer::Blame => self.cross = CROSS,
            Answer::Snub => {
                self.snub = ANSWER;
                self.cross = self.cross.max(ANSWER);
            }
            Answer::Point | Answer::Post(_) => {}
        }
        if !self.met {
            self.met = true;
            self.greeted = clock;
            events.push(Event::People(Met(me)));
        }
        if self.free() {
            self.doing = if answer == Answer::Charge { Doing::ToCharge } else { Doing::Answering(0.0) };
            self.on_way = 0.0;
        }
        events.push(Event::People(Answered(me, answer)));
    }

    /// They saw the rover break something of theirs. An arm out at where it
    /// was, and no wave for the next few hours. One breakage, one telling.
    pub(crate) fn saw_broken(&mut self, me: usize, at: Vec3, clock: f64, events: &mut Vec<Event>) {
        let telling = self.cross > 0.0;
        self.greeted = clock;
        self.wave = 0.0;
        // Rocking its way out of the wreckage is not a wiggle.
        self.stung = enough::STUNG;
        if telling {
            self.cross = CROSS;
        } else {
            self.point = self.free().then_some(at);
            self.answer(me, Answer::Blame, clock, events);
        }
    }

    /// Somebody knows where a lost thing belongs if it is theirs, or if
    /// their own day takes them past the place it is missing from.
    fn knows(&self, me: usize, errand: &Errand) -> bool {
        let passes = |spots: &[Spot]| spots.iter().any(|s| s.at.distance(errand.bench.xz()) < 120.0);
        !errand.find || errand.who == me || errand.sender == Some(me) || self.day.iter().any(|(_, plan)| matches!(plan, Plan::Round { spots, .. } if passes(spots)))
    }
}

/// A wave for a rover that comes by, once every few hours.
pub(super) fn greet(p: &mut Resident, me: usize, sore: Option<Vec3>, clock: f64, events: &mut Vec<Event>) {
    if clock - p.greeted <= 3.0 * 3600.0 {
        return;
    }
    p.greeted = clock;
    if !p.met {
        p.met = true;
        events.push(Event::People(Met(me)));
    }
    if sore.is_some() {
        // No wave for the machine that went through their wall.
        p.point = sore;
        p.cross = CROSS;
        p.doing = Doing::Answering(0.0);
        events.push(Event::People(Answered(me, Answer::Blame)));
    } else if !p.sour() {
        // Nor for one that has been running into them.
        p.wave = 2.0;
    }
}

/// Take in whatever the rover is saying, and make up their mind about it.
pub(super) fn attend(p: &mut Resident, me: usize, errands: &[Errand], a: &Around, sore: Option<Vec3>, asked: &mut Asked, events: &mut Vec<Event>) {
    // Acknowledge a greeting on the way to or from a handoff. Leave
    // the hands and the route alone, and concentrate during the lift.
    let on_job = sore.is_none()
        && matches!(p.doing, Doing::Fetching | Doing::Carrying | Doing::ToGift | Doing::ToRover | Doing::Confronting | Doing::Hoisting(_) | Doing::Hauling(_));
    let near = a.rover.pos.xz().distance(p.at());
    // Whoever has it in their arms sees its lamps blink, whichever way they point.
    let sees = |g: Gesture| g.seen(a.rover, p.pos) || (g == Gesture::Flash && p.holding_rover());
    let Some((gesture, serial)) = a.gesture.filter(|&(g, serial)| serial != p.gestured && sees(g) && (p.free() || (on_job && near < BODY_RANGE))) else {
        return;
    };
    p.gestured = serial;
    let far = near > BODY_RANGE;
    // Hailed from close by, they look the machine over and see what it is after.
    let hailed = gesture != Gesture::Nod && !far && !on_job && p.stung <= 0.0 && sore.is_none() && !p.sour();
    let seen = a.plight.filter(|_| hailed).and_then(|s| size_up(p, me, errands, a, s, asked));
    let answer = match gesture {
        _ if seen.is_some() => seen,
        _ if p.stung > 0.0 => None,
        _ if sore.is_some() => {
            p.point = sore;
            Some(Answer::Blame)
        }
        // Lamps blinked from down the road are no way to say sorry.
        Gesture::Flash if p.sour() && far => None,
        Gesture::Wiggle | Gesture::Flash => p.hear(if on_job { Answer::Nod } else { Answer::Wave }),
        // A nod back is for a machine they know. A stranger only watches it rock.
        Gesture::Nod if p.met => p.hear(Answer::Nod),
        Gesture::Nod => None,
    };
    match answer {
        // Lamps blinked from down the road: a wave, and back to work.
        Some(Answer::Wave) if far => {
            p.wave = 1.8;
            p.gaze = Some(a.rover.pos + Vec3::Y * 0.15);
            events.push(Event::People(Answered(me, Answer::Wave)));
        }
        Some(answer) => p.answer(me, answer, a.clock, events),
        None => {}
    }
}

/// What they can do for a rover in this state. None if a hello is all it is after.
fn size_up(p: &mut Resident, me: usize, errands: &[Errand], a: &Around, s: Plight, asked: &mut Asked) -> Option<Answer> {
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
    let about = s.item.and_then(|item| errands.iter().position(|e| e.item == item && e.stage == Stage::Waiting));
    match about {
        // Their own: they will have it off the rack as soon as it stops.
        _ if about.is_some_and(|e| errands[e].who == me) || s.whose == Some(me) => None,
        Some(e) if p.knows(me, &errands[e]) => {
            let at = errands[e].collection.as_ref().map_or(asked.whereabouts[errands[e].who], |(spot, _)| {
                let at = spot.at;
                Vec3::new(at.x, a.world.height(at.x, at.y) + 1.0, at.y)
            });
            p.point = Some(at);
            asked.told.push((e, me, at.xz()));
            Some(Answer::Point)
        }
        Some(_) => Some(Answer::Shrug),
        None => s.belongs.map(|at| {
            p.point = Some(at);
            Answer::Point
        }),
    }
}

/// Stood there letting it know: seconds since they turned to it.
pub(super) fn step(p: &mut Resident, rover: &Rover, t: f32, dt: f32) {
    p.speed = 0.0;
    p.target = None;
    p.gaze = Some(rover.pos + Vec3::Y * 0.15);
    let to_rover = rover.pos.xz() - p.at();
    match p.point {
        // A look at it, and then a shoulder.
        _ if p.snub > 0.0 => {
            if t > 0.35 {
                let side = if to_rover.dot(dir(p.heading).perp()) > 0.0 { -1.0 } else { 1.0 };
                let off = p.at() - to_rover.normalize_or_zero() * 3.0 + to_rover.perp().normalize_or_zero() * side * 3.0;
                p.gaze = Some(Vec3::new(off.x, p.pos.y + 1.05 * p.build.height, off.y));
                p.turn(heading_to(off - p.at()), dt);
            }
        }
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
