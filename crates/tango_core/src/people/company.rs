// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Neighbours who come across one another. Two people passing on the road
//! nod, or stop for a word; two who are standing or sitting near each other
//! fall into conversation, leave off and start again. It happens wherever
//! they happen to meet, and it is only ever a layer over what they were
//! doing: anything that wants them, a parcel, a shower, a rover on its
//! side, ends it. What they find to talk about is in `gossip`.

use super::*;
use crate::gossip::Topic;
use std::collections::HashMap;

/// How near two people pass before either says anything, m.
const HAIL: f32 = 2.5;
/// How near two who are staying put have to be to talk, m.
const EARSHOT: f32 = 3.1;
/// The island in squares, to look for company in: wider than earshot, m.
const SQUARE: f32 = 5.0;
/// One of them has the floor for about this long, s.
pub(crate) const TURN: f32 = 3.2;
/// A subject is good for this many turns: said, answered, gone into, let go.
pub(crate) const BEATS: u32 = 4;
/// Stopped for a word on the way somewhere, nobody stops for another for
/// this long, island seconds.
const ONCE: f64 = 3600.0;
/// Nobody gets nearer than this to somebody they are walking past, m,
/// for people of ordinary build.
const ELBOWS: f32 = 0.62;

/// A word, or a proper stop, with somebody.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Talk {
    pub with: usize,
    /// Seconds so far, and how many it will run to.
    pub t: f32,
    lasts: f32,
    /// A nod on the way by. Nobody breaks step for it.
    pub passing: bool,
    /// Which of the two opens.
    first: bool,
    /// It ends in both of them laughing.
    pub(crate) funny: bool,
    /// What it is about, and which stretch of the talk that was for.
    pub(crate) topic: Option<(u32, Topic)>,
    /// Something they have both turned to look at. The one speaking points.
    pub(crate) look: Option<Vec3>,
    /// The stretch of it that put somewhere new on the rover's map.
    pub(crate) noted: Option<u32>,
}

impl Talk {
    fn turn(&self) -> u32 {
        (self.t / TURN) as u32
    }

    /// How many subjects in they are.
    pub(crate) fn round(&self) -> u32 {
        self.turn() / BEATS
    }

    /// Where they have got to with this one.
    pub fn beat(&self) -> u32 {
        self.turn() % BEATS
    }

    /// Seconds since whoever has the floor took it.
    pub fn into_turn(&self) -> f32 {
        self.t % TURN
    }

    /// Whether there is time to say something and have it answered.
    pub(crate) fn room(&self) -> bool {
        !self.passing && self.lasts - (self.round() * BEATS) as f32 * TURN > 2.0 * TURN
    }

    pub fn topic(&self) -> Option<Topic> {
        self.topic.filter(|(round, _)| *round == self.round()).map(|(_, topic)| topic)
    }

    /// Whether the rover has just learned of somewhere from this.
    pub fn noted(&self) -> bool {
        self.noted == Some(self.round())
    }

    /// Whether this one brought up the subject. They take it in turns.
    pub fn opened(&self) -> bool {
        self.round().is_multiple_of(2) == self.first
    }

    /// Whether this one has the floor just now.
    pub fn speaking(&self) -> bool {
        !self.passing && !self.laughing() && self.beat().is_multiple_of(2) == self.opened()
    }

    /// The end of a good one: both of them, at the same moment.
    pub fn laughing(&self) -> bool {
        self.funny && (1.6..3.6).contains(&(self.lasts - self.t))
    }

    /// Time for a look at whatever is going on nearby.
    fn idle(&self) -> bool {
        !self.speaking() && self.beat() == BEATS - 1
    }
}

/// A number from 0 to 1 that these two would get again at this time.
pub(super) fn chance(i: usize, k: usize, clock: f64, salt: u32) -> f32 {
    let mut n = (i as u32).wrapping_mul(374_761_393) ^ (k as u32).wrapping_mul(668_265_263) ^ ((clock / 600.0) as u32).wrapping_mul(2_246_822_519) ^ salt.wrapping_mul(3_266_489_917);
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 0xffff) as f32 / 65535.0
}

/// Out, unhurried, and with nothing in particular calling them away.
fn easy(p: &Resident) -> bool {
    p.at_ease_indoors() && p.heed.is_none() && p.tale.is_none() || (p.free() || p.soaking()) && p.job.is_none() && !p.sheltering && !p.called_out && p.station.is_none() && p.body.is_none() && p.cross == 0.0 && !p.boarding()
}

/// Somewhere to be for a while, rather than on the way there.
fn staying(p: &Resident) -> bool {
    matches!(p.doing, Doing::At(_)) || p.soaking() || p.at_ease_indoors()
}

/// The same four walls round both of them, or none round either.
fn together(a: &Resident, b: &Resident) -> bool {
    a.room.as_ref().map(|r| r.house) == b.room.as_ref().map(|r| r.house)
}

fn walled_off(world: &World, a: &Resident, b: &Resident) -> bool {
    if a.room.is_some() {
        return !together(a, b);
    }
    [0.3, 0.5, 0.7].into_iter().any(|f| {
        let q = a.pos.lerp(b.pos, f) + Vec3::Y * 1.3;
        world.obstacles_near(q.x, q.z).any(|o| {
            let l = o.to_local(q).abs();
            l.x < o.half.x && l.y < o.half.y && l.z < o.half.z
        })
    })
}

/// Where somebody's eyes are, near enough.
pub(super) fn face(p: &Resident) -> Vec3 {
    p.pos + Vec3::Y * p.build.height * (0.92 - 0.3 * p.crouch - 0.26 * p.seat)
}

/// Carry on the conversations of everybody whose turn it is, and let new
/// ones start.
pub(super) fn step(people: &mut [Resident], world: &World, clock: f64) {
    for i in 0..people.len() {
        let dt = people[i].turn.lives;
        if dt == 0.0 {
            continue;
        }
        people[i].behind = None;
        let Some(mut talk) = people[i].talk else { continue };
        let k = talk.with;
        let both = people.get(k).is_some_and(|q| q.talk.is_some_and(|t| t.with == i));
        let ok = both && easy(&people[i]) && easy(&people[k]) && people[i].pos.distance(people[k].pos) < EARSHOT + 1.4;
        let before = (talk.t / TURN) as u32;
        talk.t += dt;
        if !ok || talk.t >= talk.lasts {
            // Whichever of them comes first in the list sees it out for both.
            for (a, b) in [(i, k), (k, i)] {
                let Some(p) = people.get_mut(a) else { continue };
                if p.talk.is_some_and(|t| t.with == b) {
                    p.talk = None;
                    if ok && !talk.passing && !staying(p) {
                        p.wave = p.wave.max(1.1);
                    }
                }
            }
            continue;
        }
        // Nodding along to somebody else's story.
        let turn = (talk.t / TURN) as u32;
        if turn != before && !talk.speaking() && turn % 3 != 0 {
            people[i].nod = 1.4;
        }
        people[i].talk = Some(talk);
    }
    // Only somebody in the same bit of the island can be near enough. Nobody
    // is moved further than the slack in a square while this goes on.
    let square = |p: Vec3| ((p.x / SQUARE).floor() as i32, (p.z / SQUARE).floor() as i32);
    let mut about: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (i, p) in people.iter().enumerate().filter(|(_, p)| p.in_sight()) {
        about.entry(square(p.pos)).or_default().push(i);
    }
    let mut round = Vec::new();
    for due in 0..people.len() {
        if people[due].turn.lives == 0.0 || !people[due].in_sight() {
            continue;
        }
        let (x, z) = square(people[due].pos);
        round.clear();
        round.extend((-1..=1).flat_map(|dx| (-1..=1).map(move |dz| (x + dx, z + dz))).filter_map(|at| about.get(&at)).flatten().copied());
        // In the order they are in, whichever square they are found in.
        round.sort_unstable();
        for &near in &round {
            // Two who both have their turn now are only looked at once.
            if near == due || (near < due && people[near].turn.lives > 0.0) {
                continue;
            }
            let (i, k) = (due.min(near), due.max(near));
            let (a, b) = (&people[i], &people[k]);
            let apart = a.pos.distance(b.pos);
            if apart > EARSHOT || !a.in_sight() || !b.in_sight() || !together(a, b) {
                continue;
            }
            // Two on the same bit of verge edge round each other.
            if apart > 1e-3 && a.room.is_none() && a.body.is_none() && b.body.is_none() {
                let room = ELBOWS * 0.5 * (a.build.bulk + b.build.bulk);
                let way = (a.at() - b.at()).normalize_or(Vec2::X);
                // Two bound the same way fall into file: whoever is a step
                // behind eases off, or they would shoulder one another along
                // the whole road.
                let on = dir(a.heading);
                let file = apart < room && a.doing == Doing::Walking && b.doing == Doing::Walking && on.dot(dir(b.heading)) > 0.7;
                if file {
                    let (back, ahead) = if way.dot(on) < 0.0 { (i, k) } else { (k, i) };
                    let pace = people[ahead].speed * 0.7;
                    people[back].behind = Some(people[back].behind.map_or(pace, |p| p.min(pace)));
                }
                for (who, way) in [(i, way), (k, -way)] {
                    let nudge = (room - apart).clamp(0.0, if file { 0.15 } else { 0.7 } * people[who].turn.lives);
                    if nudge > 0.0 {
                        let by = way * nudge;
                        if people[who].doing == Doing::Walking {
                            // Aside, never back the way they came: a knot of
                            // people is something to get through, not a wall.
                            let on = dir(people[who].heading);
                            // Nor is anybody in file hurried on from behind.
                            let along = by.dot(on);
                            people[who].shift(world, by - on * if file { along } else { along.min(0.0) });
                        }
                    }
                }
            }
            let (a, b) = (&people[i], &people[k]);
            let settled = staying(a) && staying(b);
            if a.talk.is_some() || b.talk.is_some() || !easy(a) || !easy(b) || apart > if settled { EARSHOT } else { HAIL } {
                continue;
            }
            if a.spoke.iter().any(|&(w, until)| w == k && until > clock) || walled_off(world, a, b) {
                continue;
            }
            // Company at a bench comes round to talking again before long.
            // On the road, about half the time a nod will do, and always
            // for somebody who has stopped for one neighbour already.
            let hurried = [a, b].iter().any(|p| !staying(p) && p.held_up > clock);
            let passing = !settled && (hurried || chance(i, k, clock, 1) < 0.45);
            let long = chance(i, k, clock, 2);
            // On the way somewhere there is time for one subject and no more.
            let lasts = if passing { 1.6 } else if settled { 14.0 + 16.0 * long } else { 13.2 + 1.2 * long };
            let quiet = if settled { 600.0 + 900.0 * long as f64 } else { 5400.0 };
            let talk = Talk { with: k, t: 0.0, lasts, passing, first: long < 0.5, funny: chance(i, k, clock, 3) < 0.6, topic: None, look: None, noted: None };
            let until = clock + lasts as f64 * crate::game::TIME_RATE + quiet;
            people[i].spoke.retain(|&(w, t)| w != k && t > clock);
            people[i].spoke.push((k, until));
            people[i].talk = Some(talk);
            people[k].talk = Some(Talk { with: i, first: !talk.first, ..talk });
            if !passing {
                for who in [i, k] {
                    if !staying(&people[who]) {
                        people[who].held_up = clock + lasts as f64 * crate::game::TIME_RATE + ONCE;
                    }
                }
            }
            if passing {
                people[i].nod = 1.4;
                people[k].nod = 1.4;
            }
        }
    }
}

/// Look at whoever they are talking to, with a glance now and then at a
/// rover that has stopped by. `rover` is where it is, if it is near.
pub(super) fn attend(p: &mut Resident, other: Option<Vec3>, rover: Option<Vec3>) {
    let Some(talk) = p.talk else { return };
    if p.wave > 0.0 && rover.is_some() {
        return;
    }
    p.gaze = match rover {
        _ if talk.look.is_some() => talk.look,
        Some(at) if talk.idle() => Some(at),
        _ => other,
    };
}

/// Stopped for a word: come to a stand and turn to them.
pub(super) fn hold(p: &mut Resident, other: Option<Vec3>, dt: f32) -> bool {
    let Some(talk) = p.talk.filter(|t| !t.passing) else {
        return false;
    };
    let Some(at) = talk.look.filter(|_| talk.speaking()).or(other) else {
        return false;
    };
    p.speed = (p.speed - 5.0 * dt).max(0.0);
    p.turn(heading_to(at.xz() - p.at()), dt * 0.8);
    true
}
