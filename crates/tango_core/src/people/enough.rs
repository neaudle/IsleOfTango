// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Having had enough of a rover.
//!
//! Everybody puts up with some knocking about, and nobody with much. Each
//! knock adds to somebody's temper and time takes it off again. Once bitten
//! they see the next one coming and set their feet for it: up to a point
//! they simply stop the machine with their hands. Past their patience they
//! go over, pick it up, wheels turning or not, and put it where they would
//! sooner have it, each in their own way. Whoever has to do that twice
//! throws it (see `toss`), and further every time after.
//!
//! Being run down at speed is another matter. They are up again and after
//! it at a sprint, get hold of it whichever way up it is and still rolling,
//! and throw it the first time. How hard a knock that takes is up to them.
//!
//! They are strong, not magic. The rover hangs from forces no bigger than
//! an islander's arms, so one that is quick enough gets away, and one that
//! is quick enough bowls them over.
//!
//! Temper goes in a minute or two and leaves a grudge: no wave, no
//! directions, no hand when the rover is stuck. A wiggle once it has
//! stopped, or its lamps blinked, covers an accident, but there is only so
//! much of that to be had in a day, and having to carry the thing off uses
//! it up. After that they turn their back. Nor does it stop anybody who has
//! already had enough. Time wears a grudge away, bringing them something
//! they wanted ends it, and seeing or hearing of a good turn done to a
//! neighbour brings them round by halves.

use super::*;
use crate::game::events::PeopleEvent::PutOut;
use crate::rover::GRAVITY;
use crate::world::Surface;

/// How somebody gets rid of a machine they are holding.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Manner {
    /// Carried off out of the way and set down on its wheels.
    March,
    /// Thrown, the first time as well as the next.
    Throw,
    /// Turned over on its back like a ewe for shearing, and left.
    Upend,
}

/// How hard it is to get a rise out of somebody, and what they do then.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Nature {
    pub manner: Manner,
    /// How much temper it takes. Being put on the ground is worth 2.
    pub patience: f32,
}

/// Whoever is not named here is an ordinary islander about it.
const NATURES: &[(&str, Manner, f32)] = &[
    // Bales wool all day. A cooler weighs less.
    ("Bram", Manner::Throw, 3.0),
    // Shears, or keeps sheep: they know one way of settling an animal.
    ("Tamsin", Manner::Upend, 2.0),
    ("Sorrel", Manner::Upend, 3.5),
    // Has a yard to run, and has seen worse driving.
    ("Maro", Manner::March, 3.5),
    // Hers is the first house, and that is the least of it.
    ("Hedda", Manner::March, 1.5),
    ("Hesper", Manner::March, 1.5),
    // Sets pots, over the side, a hundred at a time.
    ("Jory", Manner::Throw, 1.5),
    // Moved up the hill for some peace.
    ("Solveig", Manner::Throw, 1.5),
    ("Gorm", Manner::Throw, 3.0),
];

pub fn nature(name: &str) -> Nature {
    let (manner, patience) = NATURES.iter().find(|n| n.0 == name).map_or((Manner::March, 2.5), |n| (n.1, n.2));
    Nature { manner, patience }
}

/// What a knock, and landing on the ground, are each worth.
pub(super) const KNOCKED: f32 = 1.0;
/// Still sore enough about the last one to look out for the next.
pub(super) const WARY: f32 = 0.5;
/// Seconds after a knock before a nod or a wiggle can pass for sorry. Until
/// then it is only a machine bouncing off their shins or lining up again.
pub(super) const STUNG: f32 = 4.0;
/// Seconds for one knock's worth to wear off.
const COOLS: f32 = 90.0;
/// Seconds for as much of a grudge to go: six hours of the island's time.
const FORGETS: f32 = 720.0;
/// How much of their patience' worth they will let go for a word alone.
const WORD: f32 = 0.5;
/// Seconds they still look cross after a word that was enough.
const EASES: f32 = 4.0;
/// How far they will go to have it out with a rover, m, and for how long, s.
const RANGE: f32 = 14.0;
const CHASE: f32 = 12.0;
/// Run down, they go further, and as fast as they can: how far, how many
/// times a walk, and how long they stay like that, s.
const HUNT: f32 = 32.0;
const SPRINT: f32 = 3.4;
const LIVID: f32 = 60.0;
/// What being run down is worth on top of the times before.
const RUN_DOWN: f32 = 2.0;
/// What an islander of ordinary build can hold up or hold back, N: a
/// hundred and fifty kilos off the ground, and as much as their feet will
/// take along it.
const LIFT: f32 = 1500.0;
const HOLD: f32 = 950.0;
/// Coming at somebody who is set for it slower than this, it is stopped, m/s.
pub(super) const SET: f32 = 2.4;
/// Seconds from getting down to it to having it up at the chest.
const DOWN: f32 = 0.45;
const UP: f32 = 1.5;
/// How high they carry it, as a share of their height.
const CHEST: f32 = 0.47;
/// Angry enough to throw it.
const THROWS: f32 = 0.6;
/// Seconds to put it down again, and to turn it over.
const SETTLE: f32 = 1.1;

/// What they are doing with a rover they have hold of.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Hold {
    /// Which way round it is across them: its nose to their right or left.
    pub(super) side: f32,
    /// Where they are taking it.
    to: Vec2,
    /// How it is to go through the air, if it is and there is room for that.
    pub throw: Option<toss::Throw>,
    /// Their hands, left and right.
    pub hands: [Vec3; 2],
}

impl Resident {
    /// They have the rover up off the ground, or are getting it there.
    pub fn holding_rover(&self) -> bool {
        matches!(self.doing, Doing::Hoisting(_) | Doing::Hauling(_) | Doing::Dumping(_))
    }

    /// The rover did them some harm.
    pub(super) fn hurt(&mut self, by: f32) {
        self.temper += by;
        self.grudge = (self.grudge + by).min(10.0);
    }

    /// Put on the ground by a rover that hit them at `pace` m/s.
    pub(super) fn run_down(&mut self, pace: f32) {
        // Whoever has thrown it once today does not wait to be hit as hard.
        let again = if self.strikes > 0.5 { 0.6 } else { 1.0 };
        if !self.young && pace > (1.5 + nature(self.name).patience) * again {
            self.livid = LIVID;
            self.put_off = 0.0;
        }
    }

    /// Cool towards the rover, and not about to do it any favours.
    pub fn sour(&self) -> bool {
        self.grudge >= WARY
    }

    /// How much more they would let go for a word.
    fn goodwill(&self) -> f32 {
        (WORD * nature(self.name).patience - self.excused).max(0.0)
    }

    /// Whether it is still any use saying sorry to them.
    pub fn open_to_a_word(&self) -> bool {
        self.goodwill() > 0.1
    }

    /// The rover says hello, or sorry: from a machine it is all one.
    /// `answer` is what they do about it with nothing between them.
    pub(super) fn hear(&mut self, answer: Answer) -> Option<Answer> {
        if self.had_enough() {
            // Too late for that.
            return None;
        }
        let ease = if self.open_to_a_word() { self.goodwill().min(self.grudge) } else { 0.0 };
        self.grudge -= ease;
        self.excused += ease;
        if ease > 0.0 {
            // Heard. It takes the edge off, and their face a moment to follow.
            self.temper = self.temper.min(0.5 * nature(self.name).patience);
            self.cross = self.cross.min(EASES);
        }
        if !self.sour() {
            self.grudge = 0.0;
            self.racket.minds = false;
            Some(if ease > 0.0 { Answer::Nod } else { answer })
        } else if ease > 0.0 {
            Some(Answer::Nod)
        } else {
            // They have heard that one. With their hands full of rover they do not even look round.
            (!roused(self)).then_some(Answer::Snub)
        }
    }

    /// It has done right by them. True if there was anything to put right.
    pub(crate) fn make_up(&mut self) -> bool {
        let was = self.sour();
        (self.grudge, self.excused, self.temper, self.cross, self.strikes, self.livid) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        was
    }

    /// They saw it do somebody else a good turn, or heard about one. True if
    /// that was enough to bring them round.
    pub(crate) fn think_better(&mut self) -> bool {
        let was = self.sour();
        self.grudge *= 0.5;
        self.excused *= 0.5;
        was && !self.sour()
    }

    /// What they would put behind a throw. Under `THROWS` they would sooner
    /// just carry it off.
    fn anger(&self) -> f32 {
        if self.livid > 0.0 {
            return self.strikes + RUN_DOWN;
        }
        let nature = nature(self.name);
        let over = (self.temper / nature.patience - 1.0).clamp(0.0, 1.0);
        self.strikes + 0.5 * over + if nature.manner == Manner::Throw { 1.0 } else { 0.0 }
    }

    /// Past putting up with it.
    pub fn had_enough(&self) -> bool {
        self.livid > 0.0 || self.temper >= nature(self.name).patience
    }

    /// How fast something can be going and still be stopped by hand, m/s.
    pub(super) fn set(&self) -> f32 {
        if self.livid > 0.0 { 1.6 * SET } else { SET }
    }
}

/// Busy with a rover that has gone too far.
pub(super) fn roused(p: &Resident) -> bool {
    p.holding_rover() || matches!(p.doing, Doing::Confronting | Doing::Bracing(_))
}

pub(super) fn cool(p: &mut Resident, dt: f32) {
    p.temper = (p.temper - dt / COOLS).max(0.0);
    p.grudge = (p.grudge - dt / FORGETS).max(0.0);
    p.excused = (p.excused - dt / FORGETS).max(0.0);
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

/// Sore enough to stand their ground when it comes at them again.
pub(super) fn set_on_stopping(p: &Resident) -> bool {
    (p.temper >= WARY || p.livid > 0.0) && able(p)
}

/// Everybody within sight of a child being knocked over minds about it.
pub(super) fn witness(people: &mut [Resident]) {
    let down = |p: &&Resident| p.young && p.doing == Doing::Sprawled(0.0) && p.body.is_some_and(|b| b.floored_by_player());
    let Some((at, pace)) = people.iter().find(down).map(|p| (p.at(), p.body.map_or(0.0, |b| b.struck()))) else {
        return;
    };
    for p in people.iter_mut().filter(|p| able(p) && p.at().distance(at) < RANGE) {
        p.hurt(2.0 * KNOCKED);
        p.run_down(pace);
        p.cross = p.cross.max(balance::SORE);
    }
}

/// How far off and how far up or down the hill they will go after it, m.
fn reaches(p: &Resident) -> (f32, f32) {
    if p.livid > 0.0 { (HUNT, 6.0) } else { (RANGE, 2.0) }
}

/// See whether this is the moment somebody does something about it.
/// `taken` is somebody else already seeing to the machine.
pub(super) fn notice(p: &mut Resident, rover: &Rover, taken: bool) {
    if !set_on_stopping(p) || (rover.pos.y - p.pos.y).abs() > reaches(p).1 {
        return;
    }
    // Here it comes again.
    let (rel, v) = (p.at() - rover.pos.xz(), rover.vel.xz());
    let t = rel.dot(v) / v.length_squared().max(0.01);
    if v.length() > balance::NUDGE && (0.0..0.75).contains(&t) && (rel - v * t).length() < 0.4 + p.radius() {
        p.doing = Doing::Bracing(0.0);
        p.job = None;
        p.on_way = 0.0;
        p.speed = 0.0;
        p.target = None;
        return;
    }
    if !taken && p.had_enough() && p.put_off == 0.0 && rel.length() < reaches(p).0 && !rover.flooded {
        p.doing = Doing::Confronting;
        p.job = None;
        p.on_way = 0.0;
        p.target = None;
        p.cross = p.cross.max(balance::SORE);
    }
}

/// Somewhere to be rid of it: clear, level and dry all the way, with no bank
/// beyond for it to roll down, off the road for choice, and the way they are
/// facing if it is all the same.
fn away(p: &Resident, world: &World) -> Option<Vec2> {
    let from = p.at();
    let beyond = 1.3;
    for walk in [8.0, 6.0, 4.0, 2.5] {
        let end = |d: Vec2| from + d * (walk + beyond);
        let fit = |d: &Vec2| {
            let on = |far: f32| {
                let at = end(*d) + *d * far;
                (world.height(at.x, at.y) - p.pos.y).abs() < 1.2 && world.dry(at.x, at.y)
            };
            super::open(world, from, end(*d)) && on(0.0) && on(3.0) && on(6.0)
        };
        let worth = |d: Vec2| {
            let road = matches!(world.ground(end(d).x, end(d).y).surface, Surface::Asphalt | Surface::Gravel | Surface::Dirt);
            d.dot(dir(p.heading)) - if road { 1.5 } else { 0.0 }
        };
        let ways = (0..16).map(|k| dir(p.heading + k as f32 * std::f32::consts::TAU / 16.0));
        if let Some(d) = ways.filter(fit).max_by(|&a, &b| worth(a).total_cmp(&worth(b))) {
            return Some(from + d * walk);
        }
    }
    None
}

/// Bear up a rover so that its middle is at `at` and it lies as `rot`, moving
/// along at `with`, with no more than their arms have in them.
fn bear(p: &Resident, rover: &mut Rover, (at, rot): (Vec3, Quat), with: Vec3) {
    let m = rover.spec.mass;
    let want = ((at - rover.pos) * 130.0 + (with - rover.vel) * 21.0 + Vec3::Y * GRAVITY) * m;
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

/// How they hold it: square across them, `up` off the ground and rolled over
/// by `roll`.
fn held(p: &Resident, up: f32, roll: f32) -> (Vec3, Quat) {
    let at = p.pos + p.forward() * (0.32 + 0.12 * p.build.height) + Vec3::Y * up;
    let rot = Quat::from_rotation_y(-(p.heading + p.hold.side * std::f32::consts::FRAC_PI_2)) * Quat::from_rotation_z(roll);
    (at, rot)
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
        to: p.at(),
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
        Doing::Bracing(t) => {
            brace(p, a, t, dt);
            0.42
        }
        Doing::Hoisting(t) => hoist(p, a, crowd, near, t, dt),
        Doing::Hauling(t) => {
            haul(p, a, near, t, dt);
            0.0
        }
        Doing::Dumping(t) => dump(p, me, a, t, dt, events),
        _ => 0.0,
    }
}

/// Over there, at a run, and round to the side of it. Whoever was run down
/// does not go round.
fn confront(p: &mut Resident, a: &mut Around, near: f32, dt: f32) {
    p.on_way += dt;
    let livid = p.livid > 0.0;
    let (far, up) = reaches(p);
    if p.on_way > CHASE || near > far + 6.0 || a.rover.flooded || (a.rover.pos.y - p.pos.y).abs() > up {
        // It got away, or into the water.
        p.put_off = 6.0;
        p.doing = Doing::Pause(0.0);
        return;
    }
    p.hurry = if livid { SPRINT } else { 2.0 };
    if p.seat > 0.1 {
        // Up off the bench first.
        p.speed = 0.0;
        return;
    }
    let at = a.rover.pos.xz();
    let flank = (a.rover.rot * Vec3::X).xz().normalize_or_zero();
    let across = (p.at() - at).dot(flank);
    let ready = 0.42 + 0.12 * p.build.height;
    // Side on to it, if it will stand still for that.
    if !livid && a.rover.vel.length() < 0.8 && across.abs() < 0.8 * near {
        p.walk(a.world, at + flank * across.signum() * (ready + 0.25), 0.15, dt);
        return;
    }
    let there = if livid {
        let there = near < ready + 0.15;
        if !there {
            // Where it is going, not where it was.
            let ahead = a.rover.vel.xz() * (near / p.pace()).min(1.0);
            p.walk(a.world, at + ahead, 0.1, dt);
        }
        there
    } else {
        p.walk(a.world, at, ready + 0.15, dt)
    };
    let (square, matched) = if livid { (0.7, 4.5) } else { (0.3, 2.2) };
    // However fast they came, one that is standing still can be taken hold of.
    let past = a.rover.vel.xz().length().min((a.rover.vel.xz() - dir(p.heading) * p.speed).length());
    if there && p.turn(heading_to(at - p.at()), dt).abs() < square && past < matched {
        grab(p, a.rover);
    }
}

/// Feet set and both hands out.
fn brace(p: &mut Resident, a: &mut Around, t: f32, dt: f32) {
    p.speed = 0.0;
    p.turn(heading_to(a.rover.pos.xz() - p.at()), dt * 1.6);
    let (middle, fwd, side, half) = balance::footprint(a.rover);
    let to = middle - p.at();
    let near = Vec2::new(-to.dot(side), -to.dot(fwd)).clamp(-half, half);
    let hull = side * near.x + fwd * near.y;
    let gap = -to - hull;
    let out = gap.normalize_or(-fwd);
    let contact = Vec3::new(middle.x + hull.x, a.rover.pos.y + 0.02, middle.y + hull.y);
    let closing = a.rover.point_vel(contact).xz().dot(out);
    let depth = (1.0 - gap.length() / (0.3 * p.build.height + p.radius())).clamp(0.0, 1.0);
    // Left and right as they see it, facing it.
    let across = Vec3::new(out.y, 0.0, -out.x) * 0.13;
    p.hold.hands = [contact - across, contact + across];
    if depth > 0.0 {
        let f = (900.0 * depth + 330.0 * closing.max(0.0)).min(HOLD * p.build.bulk);
        a.rover.shove(contact, -Vec3::new(out.x, 0.0, out.y) * f);
        // Stopped dead, and in their hands.
        if closing < 0.4 {
            p.on_way += dt;
        }
    }
    p.doing = Doing::Bracing(t + dt);
    if p.on_way > 0.4 {
        p.hurt(KNOCKED);
        p.stung = STUNG;
        p.cross = p.cross.max(balance::SORE);
        if p.had_enough() {
            grab(p, a.rover);
        } else {
            // Off you go, then.
            a.rover.vel -= Vec3::new(out.x, 0.0, out.y) * (45.0 * p.build.bulk / a.rover.spec.mass);
            p.doing = Doing::Pause(0.0);
        }
    } else if t > 1.2 && (depth == 0.0 || t > 3.0) {
        p.doing = Doing::Pause(0.0);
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
        let to = (held(p, 0.0, 0.0).0 - a.rover.pos).xz() * 60.0 + (dir(p.heading) * p.speed - a.rover.vel.xz()) * 15.0;
        let pull = (to * a.rover.spec.mass).clamp_length_max(HOLD * p.build.bulk);
        a.rover.push += Vec3::new(pull.x, 0.0, pull.y);
        return 0.9;
    }
    let k = ((t - DOWN) / (UP - DOWN)).clamp(0.0, 1.0);
    let k = k * k * (3.0 - 2.0 * k);
    let (ground, chest) = (a.rover.spec.ride_height(), CHEST * p.build.height);
    let at = held(p, ground + (chest - ground) * k, 0.0);
    bear(p, a.rover, at, Vec3::ZERO);
    if t > UP && (at.0.y - a.rover.pos.y).abs() < 0.12 {
        let anger = p.anger();
        p.hold.throw = if anger < THROWS { None } else { toss::aim(p, a.world, a.rover, crowd, anger) };
        p.hold.to = if p.hold.throw.is_some() { p.at() } else { away(p, a.world).unwrap_or(p.at()) };
        p.stuck = 0.0;
        p.doing = Doing::Hauling(0.0);
    } else if t > UP + 2.5 {
        // Something else has hold of it, and is stronger.
        (p.temper, p.livid) = (0.0, 0.0);
        p.put_off = 30.0;
        p.shrug = 1.9;
        p.doing = Doing::Pause(0.0);
    }
    0.9 * (1.0 - k)
}

/// Off with it, at arm's length from their shirt.
fn haul(p: &mut Resident, a: &mut Around, near: f32, t: f32, dt: f32) {
    p.hurry = 0.85;
    let there = p.walk(a.world, p.hold.to, 0.2, dt);
    if there {
        p.speed = (p.speed - 5.0 * dt).max(0.0);
    }
    let at = held(p, CHEST * p.build.height, 0.0);
    bear(p, a.rover, at, p.forward() * p.speed);
    p.hold.hands = hands(p, a.rover);
    p.doing = if near > 1.6 {
        // Out of their hands: it caught on something.
        p.temper *= 0.5;
        Doing::Pause(0.0)
    } else if (there && p.speed == 0.0) || p.stuck > 2.0 || t > 14.0 {
        Doing::Dumping(0.0)
    } else {
        Doing::Hauling(t + dt)
    };
}

/// And that is where it can stay.
fn dump(p: &mut Resident, me: usize, a: &mut Around, t: f32, dt: f32, events: &mut Vec<Event>) -> f32 {
    p.speed = 0.0;
    p.hold.hands = hands(p, a.rover);
    let nature = nature(p.name);
    if let Some(throw) = p.hold.throw {
        // Round to face it first, and then all of it at once.
        if t == 0.0 && p.turn(throw.facing(), dt).abs() > 0.06 {
            bear(p, a.rover, held(p, CHEST * p.build.height, 0.0), Vec3::ZERO);
            return 0.0;
        }
        let (gone, crouch) = throw.step(p, a.rover, t, dt);
        p.doing = Doing::Dumping(t + dt);
        if gone {
            settled(p, me, Manner::Throw, events);
            p.doing = Doing::SeeingOff(0.0);
        }
        return crouch;
    }
    // Somebody who would have thrown it, with no room to, makes do.
    let manner = if nature.manner == Manner::Throw { Manner::March } else { nature.manner };
    let chest = CHEST * p.build.height;
    let ground = a.rover.spec.ride_height() + 0.02;
    let part = |t: f32| (t / SETTLE).clamp(0.0, 1.0);
    let (at, crouch, lasts) = match manner {
        Manner::March | Manner::Throw => {
            let down = part(t);
            (held(p, chest + (ground - chest) * down, 0.0), 0.9 * down, SETTLE + 0.25)
        }
        Manner::Upend => {
            // Over first, where there is room for it, and then down.
            let (turned, down) = (part(t), part(t - 0.8 * SETTLE));
            (held(p, chest + (0.24 - chest) * down, std::f32::consts::PI * turned), 0.85 * down, 1.9 * SETTLE)
        }
    };
    if t < lasts {
        bear(p, a.rover, at, Vec3::ZERO);
        p.doing = Doing::Dumping(t + dt);
        return crouch;
    }
    settled(p, me, manner, events);
    p.doing = Doing::Pause(-0.8);
    crouch
}

/// That is that. Not that it is forgotten.
fn settled(p: &mut Resident, me: usize, manner: Manner, events: &mut Vec<Event>) {
    let patience = nature(p.name).patience;
    events.push(Event::People(PutOut(me, manner)));
    (p.temper, p.livid) = (0.5 * patience, 0.0);
    p.grudge *= 0.7;
    p.strikes = (p.strikes + 1.0).min(4.0);
    // Nor is there a word for it, until they have had some time.
    p.excused = p.excused.max(WORD * patience);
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
    fn everybody_with_a_nature_of_their_own_lives_here() {
        let (people, _) = crate::island::people(&World::new(42));
        for (name, ..) in NATURES {
            assert!(people.iter().any(|p| p.name == *name && !p.young && p.station.is_none()), "{name}");
        }
    }
}
