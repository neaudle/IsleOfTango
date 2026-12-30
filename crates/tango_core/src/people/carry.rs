// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Fetching and carrying: taking the thing somebody was waiting for off a
//! rack, off a shelf or out of a claw, and putting it where it goes.

use super::*;
use crate::{cargo, wagon};
use crate::game::events::BotEvent::Loaded;
use crate::game::events::PeopleEvent::{Finished, Handed, MadeUp};

/// Where a chore puts a thing.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Put {
    /// Set down on a shelf, standing at `stand` to do it, and left lying
    /// like `lie`.
    Shelf { at: Vec3, stand: Vec2, lie: Quat },
    /// On the rack of the depot's cooler, wherever that is standing.
    Rack,
}

/// A thing somebody moves as part of their own day whenever it is within
/// their reach: off a rack and onto a shelf, or the other way.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Chore {
    pub who: usize,
    pub item: usize,
    pub to: Put,
    /// It is standing on a shelf rather than lying loose.
    pub shelved: bool,
}

/// What somebody has gone to fetch or has in their hands.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Job {
    Errand(usize),
    Chore(Chore),
}

impl Errand {
    pub fn destination(&self) -> Vec2 {
        self.collection.as_ref().map_or(self.bench.xz(), |(spot, _)| spot.at)
    }

    pub(super) fn collect(&self, minute: f32, around: Option<&Around>) -> Option<(Spot, bool)> {
        let (spot, hours) = self.collection.as_ref()?;
        // They stay with it until the job it was wanted for is done.
        if self.stage == Stage::Working {
            return Some((*spot, true));
        }
        if self.stage != Stage::Waiting || self.delivered.is_some() {
            return None;
        }
        let expected = around.is_some_and(|a| {
            let it = &a.items[self.item];
            !it.carried && (riding(self.item, a) || it.pos.xz().distance(spot.at) < RANGE)
        });
        (expected || hours.contains(&minute)).then_some((*spot, true))
    }

    fn wanted_by(&self, who: usize) -> bool {
        self.who == who && self.stage == Stage::Waiting
    }
}

/// On the rover, in its claw, or in the wagon on its hook.
fn riding(item: usize, a: &Around) -> bool {
    let it = &a.items[item];
    a.arm.held.is_some_and(|h| h.item == item)
        || it.pos.distance(a.rover.pos) < 0.9
        || it.pos.distance(a.rover.pos) < 3.0 && a.items.iter().any(|w| wagon::towable(w.kind) && !w.braked && wagon::rides(it, w))
}

/// Would they go and pick this up right now?
fn within_reach(p: &Resident, item: usize, a: &Around, range: f32, shelved: bool) -> bool {
    let it = &a.items[item];
    (shelved || !it.carried)
        && it.vel.length() < 0.35
        && it.pos.xz().distance(p.at()) < range
        && (it.pos.y - p.pos.y).abs() < 2.5
        && a.world.high_water(it.pos.x, it.pos.z) < it.pos.y
        && (!riding(item, a) || a.rover.vel.length() < 0.35)
}

/// How far somebody goes for a thing of theirs that is lying about, and for
/// one they can see has just been driven up to them, m.
const RANGE: f32 = 14.0;
const BROUGHT: f32 = 24.0;
/// Once they have set out they go this much further before they give it up.
const FOLLOW: f32 = 4.0;

fn range(item: usize, a: &Around) -> f32 {
    if riding(item, a) { BROUGHT } else { RANGE }
}

/// Something of theirs near enough to go and get.
pub(super) fn in_reach(p: &Resident, me: usize, errands: &[Errand], a: &Around) -> Option<Job> {
    let errand = errands.iter().position(|e| e.wanted_by(me) && within_reach(p, e.item, a, range(e.item, a), false)).map(Job::Errand);
    errand.or_else(|| a.chores.iter().copied().find(|c| c.who == me && within_reach(p, c.item, a, range(c.item, a), c.shelved)).map(Job::Chore))
}

/// Something of theirs is on the rover, or in its claw.
pub(super) fn aboard(me: usize, errands: &[Errand], a: &Around) -> bool {
    errands.iter().any(|e| e.wanted_by(me) && riding(e.item, a)) || a.chores.iter().any(|c| c.who == me && !c.shelved && riding(c.item, a))
}

/// A chore follows the thing: where it goes can change under them.
pub(super) fn follow(p: &mut Resident, me: usize, chores: &[Chore]) {
    let Some(Job::Chore(old)) = p.job else { return };
    let new = chores.iter().copied().find(|c| c.who == me && c.item == old.item);
    // A hand's breadth off its shelf the thing already counts as put away.
    // That is no reason to leave it hanging there.
    if new.is_none() && matches!((p.doing, old.to), (Doing::Setting(_), Put::Shelf { .. })) {
        return;
    }
    p.job = new.map(Job::Chore);
    if new.is_some_and(|new| new.to != old.to) {
        p.path.clear();
    }
}

/// One step of it. Returns how far down they are.
pub(super) fn step(p: &mut Resident, me: usize, errands: &mut [Errand], a: &mut Around, dt: f32, events: &mut Vec<Event>) -> f32 {
    match p.doing {
        Doing::Fetching => fetch(p, me, errands, a, dt),
        Doing::Lifting(t) => return lift(p, me, errands, a, t, dt, events),
        Doing::Carrying => take(p, errands, a, dt),
        Doing::Setting(t) => return set_down(p, me, errands, a, t, dt, events),
        _ => {}
    }
    0.0
}

/// The thing they are after, and whether it stands on a shelf.
fn waiting_for(p: &Resident, me: usize, errands: &[Errand]) -> Option<(usize, bool)> {
    match p.job? {
        Job::Errand(e) => errands[e].wanted_by(me).then_some((errands[e].item, false)),
        Job::Chore(c) => Some((c.item, c.shelved)),
    }
}

fn fetch(p: &mut Resident, me: usize, errands: &[Errand], a: &Around, dt: f32) {
    match waiting_for(p, me, errands) {
        Some((item, shelved)) if within_reach(p, item, a, range(item, a) + FOLLOW, shelved) => {
            let at = a.items[item].pos.xz();
            // There may be a wall between them and it, with a door in it.
            if p.path.last().is_none_or(|end| end.distance(at) > BESIDE + 0.1) {
                p.path = path(a.world, p.at(), beside(p, a.world, at), p.radius());
            }
            if p.path.len() > 1 {
                if p.walk(a.world, p.path[0], p.corner(a.world), dt) {
                    p.path.remove(0);
                }
            } else if p.walk(a.world, at, if shelved { 1.0 } else { 0.8 }, dt) && p.turn(heading_to(at - p.at()), dt).abs() < 0.25 {
                p.doing = Doing::Lifting(0.0);
            }
        }
        // It drove off, or somebody else has it.
        _ => give_up(p),
    }
}

/// How far off a thing somebody stands who cannot stand where it is, m.
const BESIDE: f32 = 0.85;

/// Where to make for to pick up something there: the spot itself, or the
/// nearest side of whatever it is standing on.
fn beside(p: &Resident, world: &World, at: Vec2) -> Vec2 {
    if p.can_stand(world, at) {
        return at;
    }
    let sides = (0..8).map(|k| at + dir(k as f32 * std::f32::consts::FRAC_PI_4) * BESIDE);
    sides.filter(|s| p.can_stand(world, *s)).min_by(|a, b| a.distance(p.at()).total_cmp(&b.distance(p.at()))).unwrap_or(at)
}

/// Leave it, and think again about the way to wherever they should be.
fn give_up(p: &mut Resident) {
    p.path.clear();
    p.target = None;
    p.doing = Doing::Pause(0.0);
}

fn lift(p: &mut Resident, me: usize, errands: &mut [Errand], a: &mut Around, t: f32, dt: f32, events: &mut Vec<Event>) -> f32 {
    let near = |item: usize, shelved: bool| (shelved || !a.items[item].carried) && a.items[item].pos.xz().distance(p.at()) < if shelved { 1.3 } else { 1.05 };
    let Some((item, _)) = waiting_for(p, me, errands).filter(|&(item, shelved)| near(item, shelved)) else {
        give_up(p);
        return 0.0;
    };
    // Off the player's rack, or their own errand: worth telling.
    let told = matches!(p.job, Some(Job::Errand(_))) || riding(item, a);
    let it = &mut a.items[item];
    p.speed = 0.0;
    p.turn(heading_to(it.pos.xz() - p.at()), dt);
    p.reach = Some(it.pos);
    let crouch = p.stoop(it.pos.y);
    let ready = (p.crouch - crouch).abs() < 0.12;
    p.doing = Doing::Lifting(t + if ready { dt } else { 0.0 });
    if t > 0.7 {
        if a.arm.held.is_some_and(|h| h.item == item) {
            a.arm.open();
        }
        it.carried = true;
        it.vel = Vec3::ZERO;
        it.ang = Vec3::ZERO;
        // On a collection run the driver's job ends here. The work at
        // the other end still waits for the part to reach the bench.
        if let Some(Job::Errand(e)) = p.job && errands[e].collection.is_some() {
            errands[e].delivered.get_or_insert(a.clock);
        }
        p.carrying = Some(item);
        p.doing = Doing::Carrying;
        p.path.clear();
        if told {
            events.push(Event::People(Handed(me, item)));
            if p.make_up() {
                events.push(Event::People(MadeUp(me)));
            }
        }
    }
    crouch
}

fn take(p: &mut Resident, errands: &[Errand], a: &Around, dt: f32) {
    // Where to stand, and what to face, to set it down.
    let (stand, towards) = match (p.job, a.bot.as_deref()) {
        (Some(Job::Errand(e)), _) => (errands[e].stand, errands[e].bench.xz()),
        (Some(Job::Chore(Chore { to: Put::Shelf { at, stand, .. }, .. })), _) => (stand, at.xz()),
        (Some(Job::Chore(Chore { to: Put::Rack, .. })), Some(bot)) => {
            // Beside the cooler, whichever side they are already on.
            let rack = cargo::rack_centre(bot).xz();
            let right = (bot.rot * Vec3::X).xz().normalize_or_zero();
            let side = if (p.at() - rack).dot(right) < 0.0 { -1.0 } else { 1.0 };
            (rack + right * side * 0.8, rack)
        }
        _ => {
            p.doing = Doing::Walking;
            return;
        }
    };
    if p.path.last().is_none_or(|end| end.distance(stand) > 0.3) {
        p.path = path(a.world, p.at(), stand, p.radius());
    }
    let last = p.path.len() == 1;
    if p.walk(a.world, p.path[0], p.corner(a.world), dt) {
        if !last {
            p.path.remove(0);
        } else if p.turn(heading_to(towards - p.at()), dt).abs() < 0.15 {
            p.doing = Doing::Setting(0.0);
        }
    }
}

fn set_down(p: &mut Resident, me: usize, errands: &mut [Errand], a: &mut Around, t: f32, dt: f32, events: &mut Vec<Event>) -> f32 {
    let Some(item) = p.carrying else {
        p.doing = Doing::Walking;
        return 0.0;
    };
    // Where it ends up and which way it lies there.
    let (bench, lie) = match (p.job, a.bot.as_deref()) {
        (Some(Job::Errand(e)), _) => (errands[e].bench, Quat::from_rotation_y(-errands[e].bench_yaw)),
        (Some(Job::Chore(Chore { to: Put::Shelf { at, lie, .. }, .. })), _) => (at, lie),
        (Some(Job::Chore(Chore { to: Put::Rack, .. })), Some(bot)) if bot.vel.length() < 0.5 && cargo::rack_centre(bot).xz().distance(p.at()) < 1.3 => {
            (cargo::rack_centre(bot) + bot.up() * (a.items[item].half.y + 0.012), bot.rot)
        }
        // It drove off from under their hands.
        _ => {
            p.doing = Doing::Carrying;
            p.path.clear();
            return 0.0;
        }
    };
    let crouch = p.stoop(bench.y);
    p.doing = Doing::Setting(t + dt);
    let it = &mut a.items[item];
    let k = (t / 0.8).clamp(0.0, 1.0);
    it.pos = p.hands().lerp(bench, k);
    it.rot = Quat::from_rotation_y(-p.heading).slerp(lie, k);
    if t > 1.0 {
        it.pos = bench;
        it.rot = lie;
        p.carrying = None;
        match p.job.take() {
            Some(Job::Errand(e)) => {
                let errand = &mut errands[e];
                errand.delivered.get_or_insert(a.clock);
                errand.known = true;
                if errand.work > 0.0 {
                    errand.stage = Stage::Working;
                } else {
                    // It only had to come home.
                    errand.stage = Stage::Done;
                    errand.finished = Some(a.clock);
                    events.push(Event::People(Finished(e)));
                }
                p.doing = Doing::Thanking(0.0);
            }
            Some(Job::Chore(Chore { to: Put::Rack, .. })) => {
                // Let go: from here it rides like anything else.
                it.carried = false;
                it.vel = Vec3::ZERO;
                it.ang = Vec3::ZERO;
                it.wake();
                events.push(Event::Bot(Loaded(me, item)));
                p.doing = Doing::Pause(0.6);
            }
            _ => p.doing = Doing::Pause(0.9),
        }
    }
    crouch
}
