// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Fetching and carrying: taking a thing somebody has a use for off a
//! rack, off a shelf or out of a claw, and putting it where it goes.

use super::*;
use crate::cargo::ItemKind;

/// Where a chore puts a thing: set down on a shelf, standing at `stand` to
/// do it, and left lying like `lie`.
#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Put {
    pub at: Vec3,
    pub stand: Vec2,
    pub lie: Quat,
    /// How long they hold it there and knock nails into it, s.
    pub fix: f32,
}

/// A thing somebody moves as part of their own day whenever it is within
/// their reach: off a rack and onto a shelf.
#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Chore {
    pub who: usize,
    pub item: usize,
    pub to: Put,
    /// Worth going any distance for: down to the shore and back.
    pub far: bool,
}

/// How far off they have eyes for what they are after, m.
const SIGHT: f32 = 20.0;

/// How a thing lies in somebody's arms: a long one across them.
pub(super) fn held(heading: f32, it: &Item) -> Quat {
    if it.kind == ItemKind::Fish {
        // Back up against their chest, and its side to whoever comes the other way.
        return Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2 - heading) * Quat::from_rotation_z(1.05);
    }
    let across = if it.half.z > crate::cargo::LONG { std::f32::consts::FRAC_PI_2 } else { 0.0 };
    Quat::from_rotation_y(across - heading)
}

/// On the rover, or in its claw.
fn riding(item: usize, a: &Around) -> bool {
    let it = &a.items[item];
    a.arm.held.is_some_and(|h| h.item == item)
        || it.pos.distance(a.rover.pos) < 0.9
}

/// Would they go and pick this up right now?
fn within_reach(p: &Resident, item: usize, a: &Around, range: f32) -> bool {
    let it = &a.items[item];
    !it.carried
        && (range == f32::MAX || it.pos.xz().distance(p.at()) < range && (it.pos.y - p.pos.y).abs() < 2.5)
        && it.pos.y > 0.0
        // On the rack it is as still as the rover is. Somebody leaning over a
        // parked one rattles what is on it, and must not be put off by that.
        && if riding(item, a) { a.rover.vel.length() < 0.35 } else { it.vel.length() < 0.35 }
}

/// How far somebody goes for a thing of theirs that is lying about, and for
/// one they can see has just been driven up to them, m.
const RANGE: f32 = 14.0;
const BROUGHT: f32 = 24.0;
/// Once they have set out they go this much further before they give it up.
const FOLLOW: f32 = 4.0;

fn range(c: &Chore, a: &Around) -> f32 {
    if c.far { f32::MAX } else if riding(c.item, a) { BROUGHT } else { RANGE }
}

/// Something of theirs near enough to go and get.
pub(super) fn in_reach(p: &Resident, me: usize, a: &Around) -> Option<Chore> {
    a.chores.iter().copied().find(|c| c.who == me && within_reach(p, c.item, a, range(c, a)))
}

impl Resident {
    /// What they had in their hands is indoors, and so nearly are they.
    pub(crate) fn hand_over(&mut self) {
        (self.carrying, self.job) = (None, None);
        self.path.clear();
        self.target = None;
        self.doing = Doing::Walking;
    }
}

/// Something of theirs is on the rover, or in its claw.
pub(super) fn aboard(me: usize, a: &Around) -> bool {
    a.chores.iter().any(|c| c.who == me && riding(c.item, a))
}

/// A chore follows the thing: where it goes can change under them.
pub(super) fn follow(p: &mut Resident, me: usize, chores: &[Chore]) {
    let Some(old) = p.job else { return };
    let new = chores.iter().copied().find(|c| c.who == me && c.item == old.item);
    // A hand's breadth off its shelf the thing already counts as put away.
    // That is no reason to leave it hanging there.
    if new.is_none() && matches!(p.doing, Doing::Setting(_)) {
        return;
    }
    p.job = new;
    if new.is_some_and(|new| new.to != old.to) {
        p.path.clear();
    }
}

/// One step of it. Returns how far down they are.
pub(super) fn step(p: &mut Resident, a: &mut Around, dt: f32) -> f32 {
    match p.doing {
        Doing::Fetching => fetch(p, a, dt),
        Doing::Lifting(t) => return lift(p, a, t, dt),
        Doing::Carrying => take(p, a, dt),
        Doing::Setting(t) => return set_down(p, a, t, dt),
        _ => {}
    }
    0.0
}

fn fetch(p: &mut Resident, a: &Around, dt: f32) {
    match p.job {
        Some(Chore { item, far, .. }) if within_reach(p, item, a, if far { f32::MAX } else { range(&p.job.unwrap(), a) + FOLLOW }) => {
            let at = a.items[item].pos.xz();
            // They have seen it, and have eyes for nothing else.
            if at.distance(p.at()) < SIGHT {
                p.gaze = p.gaze.or(Some(a.items[item].pos));
            }
            // There may be a wall between them and it, with a door in it.
            if p.path.last().is_none_or(|end| end.distance(at) > BESIDE + 0.1) || lost(p) {
                p.path = path(a.world, p.at(), beside(p, a.world, at), p.radius());
            }
            if p.path.len() > 1 {
                if p.walk(a.world, p.path[0], p.corner(a.world), dt) {
                    p.path.remove(0);
                }
            } else if p.walk(a.world, at, if riding(item, a) { OVER } else { 0.8 }, dt)&& p.turn(heading_to(at - p.at()), dt).abs() < 0.25 {
                p.doing = Doing::Lifting(0.0);
            }
        }
        // It drove off, or somebody else has it.
        _ => give_up(p),
    }
}

/// Getting nowhere: time to think again about the way, from here.
fn lost(p: &mut Resident) -> bool {
    let lost = p.stuck > 6.0;
    if lost {
        p.stuck = 0.0;
    }
    lost
}

/// How far off a thing somebody stands who cannot stand where it is, m.
const BESIDE: f32 = 0.85;

/// How far they reach over the rover for what is on it, m.
const OVER: f32 = 0.95;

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

fn lift(p: &mut Resident, a: &mut Around, t: f32, dt: f32) -> f32 {
    let near = |item: usize| !a.items[item].carried && a.items[item].pos.xz().distance(p.at()) < 1.05;
    let Some(item) = p.after().filter(|&item| near(item)) else {
        give_up(p);
        return 0.0;
    };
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
        p.carrying = Some(item);
        p.doing = Doing::Carrying;
        p.path.clear();
    }
    crouch
}

fn take(p: &mut Resident, a: &Around, dt: f32) {
    // Where to stand, and what to face, to set it down.
    let Some(Chore { to: Put { at, stand, .. }, .. }) = p.job else {
        p.doing = Doing::Walking;
        return;
    };
    if p.path.last().is_none_or(|end| end.distance(stand) > 0.3) || lost(p) {
        p.path = path(a.world, p.at(), stand, p.radius());
    }
    let last = p.path.len() == 1;
    if p.walk(a.world, p.path[0], p.corner(a.world), dt) {
        if !last {
            p.path.remove(0);
        } else if p.turn(heading_to(at.xz() - p.at()), dt).abs() < 0.15 {
            p.doing = Doing::Setting(0.0);
        }
    }
}

fn set_down(p: &mut Resident, a: &mut Around, t: f32, dt: f32) -> f32 {
    let Some(item) = p.carrying else {
        p.doing = Doing::Walking;
        return 0.0;
    };
    // Where it ends up and which way it lies there.
    let Some(Chore { to: Put { at: bench, lie, fix, .. }, .. }) = p.job else {
        p.doing = Doing::Carrying;
        p.path.clear();
        return 0.0;
    };
    let crouch = p.stoop(bench.y);
    p.doing = Doing::Setting(t + dt);
    let it = &mut a.items[item];
    let k = (t / 0.8).clamp(0.0, 1.0);
    it.pos = p.hands().lerp(bench, k);
    it.rot = held(p.heading, it).slerp(lie, k);
    if fix > 0.0 {
        // Hands to the near end of it, and going at the nails.
        let long = it.rot * Vec3::Z * it.half.z;
        let end = it.pos + if long.dot(p.pos - it.pos) > 0.0 { long } else { -long };
        let knock = if t > 0.9 { 0.05 * (t * 15.0).sin() } else { 0.0 };
        p.gaze = Some(end);
        // From underneath, or from the front of one that stands on its edge.
        let face = it.rot * Vec3::Y;
        let near = if face.y.abs() > 0.5 {
            -Vec3::Y * (0.05 + knock)
        } else {
            face * face.dot(p.pos - it.pos).signum() * (0.17 + knock)
        };
        p.reach = Some(end + near);
    }
    if t > 1.0 + fix {
        it.pos = bench;
        it.rot = lie;
        p.carrying = None;
        p.job = None;
        p.doing = Doing::Pause(0.9);
    }
    crouch
}
