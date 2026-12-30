// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Having had enough of a rover.
//!
//! A bump is let go. Being run down is not: whoever a rover puts on the
//! ground at speed, or puts there again before they have got over the last
//! time, is up and after it at a sprint. They get hold of it whichever way up
//! it is and still rolling, and throw it (see `toss`), further every time.
//! How hard a knock that takes the first time is up to them.
//!
//! They are strong, not magic. The rover hangs from forces no bigger than
//! an islander's arms, so one that is quick enough gets away, and one that
//! is quick enough bowls them over.
//!
//! What is left is a grudge: no wave, no directions, no hand when the rover
//! is stuck. A wiggle once it has stopped, or its lamps blinked, covers an
//! accident, but not whatever made them throw it. Time wears a grudge away,
//! bringing them something they wanted ends it, and seeing or hearing of a
//! good turn done to a neighbour brings them round by halves.

use super::*;
use crate::game::events::PeopleEvent::Threw;
use crate::rover::GRAVITY;

/// How fast a rover has to be going, m/s, to have somebody after it the first
/// time it puts them on the ground. Whoever is not named takes `ORDINARY`.
const TAKES: &[(&str, f32)] = &[
    // Bales wool all day. A cooler weighs less.
    ("Bram", 4.5),
    ("Gorm", 4.5),
    // Keeps sheep, and is used to being run into.
    ("Sorrel", 5.0),
    ("Tamsin", 3.5),
    // Has a yard to run, and has seen worse driving.
    ("Maro", 5.0),
    // Hers is the first house, and that is the least of it.
    ("Hedda", 3.0),
    ("Hesper", 3.0),
    ("Jory", 3.0),
    // Moved up the hill for some peace.
    ("Solveig", 3.0),
];
const ORDINARY: f32 = 4.0;

fn takes(name: &str) -> f32 {
    TAKES.iter().find(|n| n.0 == name).map_or(ORDINARY, |n| n.1)
}

/// What a knock, and landing on the ground, are each worth.
pub(super) const KNOCKED: f32 = 1.0;
/// Still sore enough about the last one to look out for the next.
const WARY: f32 = 0.5;
/// Seconds after a knock before a nod or a wiggle can pass for sorry. Until
/// then it is only a machine bouncing off their shins or lining up again.
pub(super) const STUNG: f32 = 4.0;
/// Seconds for a knock's worth of a grudge to go: six hours of the island's time.
const FORGETS: f32 = 720.0;
/// The most of a grudge they will let go for a word: about one fall.
const WORD: f32 = 2.5;
/// Seconds they still look cross after a word that was enough.
const EASES: f32 = 4.0;
/// How near somebody has to be to see a child knocked over, m.
const SIGHT: f32 = 14.0;
/// How far they will go after it, and how far up or down the hill, m. How
/// long before they give up, s, and how many times a walk they run.
const HUNT: f32 = 32.0;
const CLIMB: f32 = 6.0;
const CHASE: f32 = 12.0;
const SPRINT: f32 = 3.4;
/// Seconds they stay like that.
const LIVID: f32 = 60.0;
/// What being run down is worth on top of the times before.
const RUN_DOWN: f32 = 2.0;
/// What an islander of ordinary build can hold up or hold back, N: a
/// hundred and fifty kilos off the ground, and as much as their feet will
/// take along it.
const LIFT: f32 = 1500.0;
const HOLD: f32 = 950.0;
/// Coming at somebody who is after it slower than this, it does not knock
/// them over again, m/s.
pub(super) const SET: f32 = 3.8;
/// Seconds from getting down to it to having it up at the chest.
const DOWN: f32 = 0.45;
const UP: f32 = 1.5;
/// How high they hold it, as a share of their height.
const CHEST: f32 = 0.47;
/// Seconds to put it down again.
const SETTLE: f32 = 1.1;

/// What they are doing with a rover they have hold of.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Hold {
    /// Which way round it is across them: its nose to their right or left.
    pub(super) side: f32,
    /// How it is to go through the air, if there is room for that.
    pub throw: Option<toss::Throw>,
    /// Their hands, left and right.
    pub hands: [Vec3; 2],
}

impl Resident {
    /// They have the rover up off the ground, or are getting it there.
    pub fn holding_rover(&self) -> bool {
        matches!(self.doing, Doing::Hoisting(_) | Doing::Dumping(_))
    }

    /// The rover did them some harm.
    pub(super) fn hurt(&mut self, by: f32) {
        self.grudge = (self.grudge + by).min(10.0);
    }

    /// Put on the ground by a rover that hit them at `pace` m/s.
    pub(super) fn run_down(&mut self, pace: f32) {
        // More than one fall's worth: it has been at them before.
        let again = self.strikes > 0.5 || self.grudge > 2.0 * KNOCKED;
        if !self.young && (again || pace > takes(self.name)) {
            self.livid = LIVID;
            self.put_off = 0.0;
        }
    }

    /// Cool towards the rover, and not about to do it any favours.
    pub fn sour(&self) -> bool {
        self.grudge >= WARY
    }

    /// Whether it is any use saying sorry to them.
    pub fn open_to_a_word(&self) -> bool {
        self.strikes < 0.5 && self.grudge <= WORD
    }

    /// The rover says hello, or sorry: from a machine it is all one.
    /// `answer` is what they do about it with nothing between them.
    pub(super) fn hear(&mut self, answer: Answer) -> Option<Answer> {
        if self.livid > 0.0 {
            // Too late for that.
            return None;
        }
        let sour = self.sour();
        if sour && !self.open_to_a_word() {
            return Some(Answer::Snub);
        }
        self.grudge = 0.0;
        self.racket.minds = false;
        if sour {
            // Heard. Their face takes a moment to follow.
            self.cross = self.cross.min(EASES);
        }
        Some(if sour { Answer::Nod } else { answer })
    }

    /// It has done right by them. True if there was anything to put right.
    pub(crate) fn make_up(&mut self) -> bool {
        let was = self.sour();
        (self.grudge, self.cross, self.strikes, self.livid) = (0.0, 0.0, 0.0, 0.0);
        was
    }

    /// They saw it do somebody else a good turn, or heard about one. True if
    /// that was enough to bring them round.
    pub(crate) fn think_better(&mut self) -> bool {
        let was = self.sour();
        self.grudge *= 0.5;
        was && !self.sour()
    }
}

/// Busy with a rover that has gone too far.
pub(super) fn roused(p: &Resident) -> bool {
    p.holding_rover() || p.doing == Doing::Confronting
}

pub(super) fn cool(p: &mut Resident, dt: f32) {
    p.grudge = (p.grudge - dt / FORGETS).max(0.0);
    p.stung = (p.stung - dt).max(0.0);
    p.livid = (p.livid - dt).max(0.0);
    p.strikes = (p.strikes - dt / FORGETS).max(0.0);
    p.amused = (p.amused - dt).max(0.0);
}

/// Grown, on their own feet with their hands free, and on dry land. What
/// they were on their way to fetch can wait.
fn able(p: &Resident) -> bool {
    !p.young && p.station.is_none() && !p.riding() && p.carrying.is_none() && (p.free() || matches!(p.doing, Doing::Pause(_) | Doing::Confronting | Doing::Fetching))
}

/// After it, and not about to step out of its way.
pub(super) fn after_it(p: &Resident) -> bool {
    p.livid > 0.0 && able(p)
}

/// Everybody within sight of a child being knocked over minds about it.
pub(super) fn witness(people: &mut [Resident]) {
    let down = |p: &&Resident| p.young && p.doing == Doing::Sprawled(0.0) && p.body.is_some_and(|b| b.floored_by_player());
    let Some((at, pace)) = people.iter().find(down).map(|p| (p.at(), p.body.map_or(0.0, |b| b.struck()))) else {
        return;
    };
    for p in people.iter_mut().filter(|p| able(p) && p.at().distance(at) < SIGHT) {
        p.hurt(2.0 * KNOCKED);
        p.run_down(pace);
        p.cross = p.cross.max(balance::SORE);
    }
}

/// See whether this is the moment somebody does something about it.
/// `taken` is somebody else already seeing to the machine.
pub(super) fn notice(p: &mut Resident, rover: &Rover, taken: bool) {
    if !taken && after_it(p) && p.put_off == 0.0 && within(p, rover, HUNT) && !rover.flooded {
        p.doing = Doing::Confronting;
        p.job = None;
        p.on_way = 0.0;
        p.target = None;
        p.cross = p.cross.max(balance::SORE);
    }
}

fn within(p: &Resident, rover: &Rover, far: f32) -> bool {
    rover.pos.xz().distance(p.at()) < far && (rover.pos.y - p.pos.y).abs() < CLIMB
}

/// Bear up a rover so that its middle is at `at` and it lies as `rot`, with
/// no more than their arms have in them.
fn bear(p: &Resident, rover: &mut Rover, (at, rot): (Vec3, Quat)) {
    let m = rover.spec.mass;
    let want = ((at - rover.pos) * 130.0 - rover.vel * 21.0 + Vec3::Y * GRAVITY) * m;
    rover.push += want.clamp_length_max(LIFT * p.build.bulk);
    let mut off = rot * rover.rot.inverse();
    if off.w < 0.0 {
        off = -off;
    }
    let (axis, angle) = off.to_axis_angle();
    let turn = (axis * angle * 90.0 - rover.ang * 17.0).clamp_length_max(220.0);
    // A flat box of its weight, near enough the same whichever way it turns.
    rover.twist += turn * (0.045 * m);
}

/// How they hold it: square across them, `up` off the ground.
fn held(p: &Resident, up: f32) -> (Vec3, Quat) {
    let at = p.pos + p.forward() * (0.32 + 0.12 * p.build.height) + Vec3::Y * up;
    (at, Quat::from_rotation_y(-(p.heading + p.hold.side * std::f32::consts::FRAC_PI_2)))
}

/// Where their hands go: under either end of it, whichever way up it is.
fn hands(p: &Resident, rover: &Rover) -> [Vec3; 2] {
    let (middle, half) = rover.spec.hull();
    let long = rover.rot * Vec3::Z * (half.z + 0.02);
    let long = if long.xz().dot(dir(p.heading).perp()) > 0.0 { long } else { -long };
    let low = rover.pos + rover.rot * middle - Vec3::Y * 0.1;
    [low - long, low + long]
}

/// Get down to it and take hold.
fn grab(p: &mut Resident, rover: &Rover) {
    let right = dir(p.heading).perp();
    p.hold = Hold {
        side: if rover.forward().xz().dot(right) < 0.0 { -1.0 } else { 1.0 },
        throw: None,
        hands: hands(p, rover),
    };
    p.doing = Doing::Hoisting(0.0);
}

/// One step of having it out with the rover. How far down they are.
pub(super) fn step(p: &mut Resident, me: usize, a: &mut Around, crowd: &[Vec2], dt: f32, events: &mut Vec<Event>) -> f32 {
    let near = a.rover.pos.xz().distance(p.at());
    p.gaze = Some(a.rover.pos + Vec3::Y * 0.1);
    p.target = None;
    p.cross = p.cross.max(4.0);
    match p.doing {
        Doing::Confronting => {
            confront(p, a, near, dt);
            0.0
        }
        Doing::Hoisting(t) => hoist(p, a, crowd, near, t, dt),
        Doing::Dumping(t) => dump(p, me, a, t, dt, events),
        _ => 0.0,
    }
}

/// Over there as fast as they can, and take hold of whatever they reach.
fn confront(p: &mut Resident, a: &mut Around, near: f32, dt: f32) {
    p.on_way += dt;
    if p.on_way > CHASE || !within(p, a.rover, HUNT + 6.0) || a.rover.flooded {
        // It got away, or into the water.
        p.put_off = 6.0;
        p.doing = Doing::Pause(0.0);
        return;
    }
    p.hurry = SPRINT;
    if p.seat > 0.1 {
        // Up off the bench first.
        p.speed = 0.0;
        return;
    }
    let (at, along) = (a.rover.pos.xz(), a.rover.vel.xz());
    if near >= 0.57 + 0.12 * p.build.height {
        // Where it is going, not where it was.
        p.walk(a.world, at + along * (near / p.pace()).min(1.0), 0.1, dt);
        return;
    }
    // However fast they came, one that is standing still can be taken hold of.
    let past = along.length().min((along - dir(p.heading) * p.speed).length());
    if p.turn(heading_to(at - p.at()), dt).abs() < 0.7 && past < 4.5 {
        grab(p, a.rover);
    }
}

/// Down with a straight back, both hands under it, and up.
fn hoist(p: &mut Resident, a: &mut Around, crowd: &[Vec2], near: f32, t: f32, dt: f32) -> f32 {
    // Heels in, for as far as the run at it takes them.
    p.speed = (p.speed - 12.0 * dt).max(0.0);
    p.shift(a.world, dir(p.heading) * p.speed * dt);
    p.hold.hands = hands(p, a.rover);
    // Held by the nose, its middle is well over a metre off.
    if near > 1.4 {
        // It was off before they had a proper hold of it.
        p.doing = Doing::Confronting;
        return 0.4;
    }
    p.doing = Doing::Hoisting(t + dt);
    if t < DOWN {
        p.turn(heading_to(a.rover.pos.xz() - p.at()), dt);
        // They have it from the moment their hands are on it: it stops, or
        // drags at them, but it does not simply drive off.
        let to = (held(p, 0.0).0 - a.rover.pos).xz() * 60.0 + (dir(p.heading) * p.speed - a.rover.vel.xz()) * 15.0;
        let pull = (to * a.rover.spec.mass).clamp_length_max(HOLD * p.build.bulk);
        a.rover.push += Vec3::new(pull.x, 0.0, pull.y);
        return 0.9;
    }
    let k = ((t - DOWN) / (UP - DOWN)).clamp(0.0, 1.0);
    let k = k * k * (3.0 - 2.0 * k);
    let (ground, chest) = (a.rover.spec.ride_height(), CHEST * p.build.height);
    let at = held(p, ground + (chest - ground) * k);
    bear(p, a.rover, at);
    if t > UP && (at.0.y - a.rover.pos.y).abs() < 0.12 {
        p.hold.throw = toss::aim(p, a.world, a.rover, crowd, p.strikes + RUN_DOWN);
        p.doing = Doing::Dumping(0.0);
    } else if t > UP + 2.5 {
        // Something else has hold of it, and is stronger.
        p.livid = 0.0;
        p.put_off = 30.0;
        p.shrug = 1.9;
        p.doing = Doing::Pause(0.0);
    }
    0.9 * (1.0 - k)
}

/// Rid of it: through the air, or down again where there is no room for that.
fn dump(p: &mut Resident, me: usize, a: &mut Around, t: f32, dt: f32, events: &mut Vec<Event>) -> f32 {
    p.speed = 0.0;
    p.hold.hands = hands(p, a.rover);
    let chest = CHEST * p.build.height;
    if let Some(throw) = p.hold.throw {
        // Round to face it first, and then all of it at once.
        if t == 0.0 && p.turn(throw.facing(), dt).abs() > 0.06 {
            bear(p, a.rover, held(p, chest));
            return 0.0;
        }
        let (gone, crouch) = throw.step(p, a.rover, t, dt);
        p.doing = Doing::Dumping(t + dt);
        if gone {
            events.push(Event::People(Threw(me)));
            p.strikes = (p.strikes + 1.0).min(4.0);
            settled(p);
            p.doing = Doing::SeeingOff(0.0);
        }
        return crouch;
    }
    let ground = a.rover.spec.ride_height() + 0.02;
    let down = (t / SETTLE).min(1.0);
    if t < SETTLE + 0.25 {
        bear(p, a.rover, held(p, chest + (ground - chest) * down));
        p.doing = Doing::Dumping(t + dt);
    } else {
        settled(p);
        p.doing = Doing::Pause(-0.8);
    }
    0.9 * down
}

/// That is that. Not that it is forgotten.
fn settled(p: &mut Resident) {
    p.livid = 0.0;
    p.grudge *= 0.7;
    p.cross = p.cross.max(12.0);
    p.put_off = 12.0;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_good_turn_done_where_they_can_see_it_brings_them_round() {
        use crate::ledger::Deed;
        let mut game = crate::game::Game::new(42);
        let who = game.people.iter().position(|p| p.outdoors() && !p.riding()).unwrap();
        let far = game.people.iter().position(|p| p.at().distance(game.people[who].at()) > 400.0).unwrap();
        for i in [who, far] {
            game.people[i].grudge = 0.9;
        }
        let at = game.people[who].at();
        game.write_down(at, Deed::Bumped(who));
        assert!(game.people[who].sour(), "that was no good turn");
        game.write_down(at, Deed::StoneCleared(0));
        assert!(!game.people[who].sour() && game.people[far].sour(), "only for somebody who knows of it");
        assert!(game.ledger.entries.iter().any(|e| e.deed == Deed::MadeUp(who)));
    }

    #[test]
    fn everybody_named_here_lives_here() {
        let (people, _) = crate::island::people(&World::new(42));
        for (name, _) in TAKES {
            assert!(people.iter().any(|p| p.name == *name && !p.young && p.station.is_none()), "{name}");
        }
    }
}
