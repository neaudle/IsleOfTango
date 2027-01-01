// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Noticing a rover, and keeping out of its way.
//!
//! Nobody has eyes in the back of their head. A rover is news to somebody
//! once it has come where they are looking, with nothing solid in between,
//! or once they can hear it: the motor when it is working, the tyres when it
//! is moving (`hearing.rs`). One that rolls up behind them with the throttle shut may get
//! as far as their ankles.
//!
//! What they have noticed they can get out of the way of, and they do it on
//! their feet. They walk round slow traffic and scramble out of the way
//! of a fast approach (`balance`).

use super::*;
use crate::hearing;

/// How far off a small machine is worth a look, m.
const SIGHT: f32 = 24.0;
/// How far round to either side they see it, as a cosine: a little behind
/// the shoulder, since nobody holds their head quite still.
const EDGE: f32 = -0.2;
/// Known about and still this near, it is not forgotten, m.
const KEPT: f32 = 14.0;
/// And seconds until it is, further off.
const FORGETS: f32 = 4.0;
/// Known about, or not there to be seen, and standing still: seconds before
/// they look again.
const GLANCES: f32 = 0.4;
/// How long a rover that is only going by, or only standing there, holds
/// anybody's eye, s.
const LOOKS: f32 = 2.5;
/// Seconds from noticing it to doing anything about it.
const WITS: f32 = 0.2;
/// It is coming at them if it would be on them within this long, s.
const COMING: f32 = 1.2;
/// How much room they want between themselves and the middle of it, over
/// and above their own girth, m.
const ROOM: f32 = 0.5;
/// And how much more if they have heard that it knocks people over, m.
const WARY: f32 = 0.35;

/// What somebody knows about a rover being there.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Noticed {
    /// Seconds more they will go on knowing it.
    left: f32,
    /// Seconds they have known it for.
    since: f32,
    /// Seconds before it is worth another look.
    again: f32,
}

impl Resident {
    /// They know the rover is there.
    pub fn noticed(&self) -> bool {
        self.noticed.left > 0.0
    }

    /// They have an eye on the rover, and have heard no good of it.
    pub fn wary(&self) -> bool {
        self.noticed() && self.news.rover() == Some(false)
    }

    /// On the same bit of ground, near enough, and not up on a bank above it.
    pub(super) fn level_with(&self, rover: &Rover) -> bool {
        (rover.pos.y - self.pos.y).abs() < 4.0
    }
}

/// Whether they can see or hear this rover from where they are.
pub(super) fn senses(p: &Resident, world: &World, rover: &Rover) -> bool {
    let to = rover.pos.xz() - p.at();
    let far = to.length();
    // A child is never still long enough to have a back to creep up on.
    let facing = || p.young || dir(p.heading).dot(to) > EDGE * far;
    // A noise comes up a bank and round a corner. A look does neither.
    let level = p.level_with(rover);
    let heard = far < hearing::rolls(rover) && (level || rover.alight() > 0.0);
    heard || level && far < SIGHT && facing() && !hearing::hidden(world, p.face_at(), rover.pos + Vec3::Y * 0.3)
}

/// Keep up with whether they know the player's rover is there.
pub(super) fn listen(p: &mut Resident, a: &Around, dt: f32) {
    let knew = p.noticed();
    let far = a.rover.pos.xz().distance(p.at());
    // Whoever is in the middle of something with it need not be told.
    let with_it = !p.free();
    let kept = with_it || (knew && far < KEPT);
    // A look costs a line of sight over the ground. One that is not going
    // anywhere will still be there, or still be hidden, a moment from now.
    let standing = a.rover.vel.length() < 0.05;
    p.noticed.again = if standing { p.noticed.again - dt } else { 0.0 };
    let sensed = kept || p.noticed.again <= 0.0 && {
        p.noticed.again = GLANCES;
        senses(p, a.world, a.rover)
    };
    p.noticed.left = if sensed { FORGETS } else { (p.noticed.left - dt).max(0.0) };
    p.noticed.since = if knew { p.noticed.since + dt } else { 0.0 };
}

/// It is still news to them.
pub(super) fn fresh(p: &Resident) -> bool {
    p.noticed() && p.noticed.since < LOOKS
}

/// They have known about the player's rover long enough to do something about it.
pub(super) fn ready(p: &Resident) -> bool {
    p.noticed() && p.noticed.since > WITS
}

/// On their own two feet and free to put them somewhere else.
fn on_foot(p: &Resident) -> bool {
    p.free() || p.doing == Doing::Carrying || chase::afoot(p) || p.doing == Doing::Football || applause::at_it(p)
}

/// Near enough that this rover could be against them, or make them step
/// aside, before anybody has looked again, m.
pub(super) fn reach(rover: &Rover) -> f32 {
    4.0 + 1.5 * rover.vel.length()
}

/// Below this speed walk round the current footprint, m/s.
const STANDING: f32 = 0.25;
/// Above a brisk walk, getting clear takes precedence over keeping one's stride.
const BRISK: f32 = 2.6;

/// A slow vehicle. Project the footprint along its actual motion, including
/// reversing and sliding sideways. Only the wheels' path needs to be clear.
#[derive(Clone, Copy, Debug)]
pub(super) struct Pass {
    at: Vec2,
    along: Vec2,
    speed: f32,
    width: f32,
    length: f32,
}

impl Pass {
    pub(super) fn new(r: &Rover) -> Option<Self> {
        let speed = r.vel.xz().length();
        if !(STANDING..BRISK).contains(&speed) {
            return None;
        }
        let along = r.vel.xz() / speed;
        let (at, fwd, side, half) = balance::footprint(r);
        let extent = |v: Vec2| v.dot(side).abs() * half.x + v.dot(fwd).abs() * half.y;
        Some(Self { at, along, speed, width: extent(along.perp()), length: extent(along) })
    }

    /// Where to put the next step. Somebody crossing the lane can let the
    /// rover pass. Somebody already in it takes the nearer open shoulder.
    pub(super) fn avoid(self, p: &Resident, world: &World, walk: Vec2) -> Option<Vec2> {
        let rel = p.at() - self.at;
        let side = self.along.perp();
        let across = rel.dot(side);
        let room = self.width + p.radius() + 0.17 + if p.wary() { WARY } else { 0.0 };
        let closing = self.along * self.speed - walk;
        let t = (rel.dot(closing) / closing.length_squared().max(0.001)).clamp(0.0, 1.65);
        let miss = rel - closing * t;
        if miss.dot(side).abs() >= room || miss.dot(self.along).abs() >= self.length + p.radius() + 0.15 {
            return None;
        }
        // Crossers ease up at the edge. Those going along the road keep
        // moving parallel to the wheels until they can turn back in.
        let along = walk.dot(self.along);
        if across.abs() >= room && along.abs() < walk.dot(side).abs() {
            let left = (across.abs() - room - 0.22).max(0.0);
            return Some(p.at() - side * across.signum() * left);
        }
        let near = if across.abs() < 0.04 { 1.0 } else { across.signum() };
        for sign in [near, -near] {
            let out = side * (sign * (room + 0.09) - across);
            // Turn more sharply when time is short. Ease back into a
            // parallel stride as soon as both feet have room.
            let clear = ((across.abs() - room + 0.22) / 0.22).clamp(0.0, 1.0);
            let forward = self.along * along * (t * 0.48).max(0.6 * clear);
            for dest in [p.at() + out + forward, p.at() + out] {
                if p.can_stand(world, dest) && way::clear(world, p.at(), dest, p.radius()) {
                    return Some(dest);
                }
            }
        }
        None
    }
}

/// Keep their place at work while taking a couple of ordinary steps.
pub(super) fn make_room(p: &mut Resident, world: &World, dt: f32) -> bool {
    for it in p.passing.into_iter().flatten() {
        if let Some(to) = it.avoid(p, world, Vec2::ZERO) {
            p.step_toward(world, to, dt);
            return true;
        }
    }
    false
}

/// The rover and the trailer, if they are standing: the middle of each and how
/// far out it reaches. Hitched up they are one thing, with no way between.
pub(super) fn parked(a: &Around) -> [Option<(Vec2, f32)>; 2] {
    let size = |r: &Rover| {
        let (middle, _, _, half) = balance::footprint(r);
        (middle, half.length())
    };
    let still = |r: &Rover| r.vel.xz().length() < STANDING;
    let rover = still(a.rover).then(|| size(a.rover));
    let Some(t) = a.trailer.as_deref() else { return [rover, None] };
    let trailer = still(&t.body).then(|| size(&t.body));
    match (rover, trailer) {
        (Some((r, far)), Some((t_at, t_far))) if t.hitched => [Some((r.midpoint(t_at), 0.5 * r.distance(t_at) + far.max(t_far))), None],
        both => [both.0, both.1],
    }
}

/// Get out of the way of a rover coming straight at them, if they know it is
/// (`ready`), and lean on one that creeps up against them. Anything quicker
/// is for `balance`.
pub(super) fn mind(p: &mut Resident, world: &World, rover: &mut Rover, ready: bool, dt: f32) {
    let rover_at = rover.pos.xz();
    let on_foot = on_foot(p);
    let rel = p.at() - rover_at;
    // As it looks to them: one keeping pace behind is not coming at them.
    let v = rover.vel.xz() - dir(p.heading) * p.speed;
    // Nor does anybody give ground who is after it.
    if on_foot && ready && rover.vel.xz().length() >= BRISK && v.length() > 0.8 {
        let t = rel.dot(v) / v.length_squared();
        let miss = rel - v * t;
        let short = ROOM + (rover.spec.body_half.x - 0.2).max(0.0) + if p.wary() { WARY } else { 0.0 } + p.radius() - miss.length();
        if (0.0..COMING).contains(&t) && short > 0.0 {
            // To the side they are already on, unless there is a wall there,
            // or water. The other way is that much further.
            let side = if miss.length() > 0.02 { miss.normalize() } else { v.perp().normalize() };
            let steps = [side * (short + 0.1), -side * (short + 0.1 + 2.0 * miss.length())];
            let clear = |by: &Vec2| p.can_stand(world, p.at() + *by) && p.can_stand(world, p.at() + *by * 0.5);
            if let Some(by) = steps.into_iter().find(clear) {
                balance::sidestep(p, world, by, rover.pos);
                return;
            }
        }
    }
    // And the two of them are solid.
    let (middle, fwd, side, half) = balance::footprint(rover);
    let rel = p.at() - middle;
    let near = Vec2::new(rel.dot(side), rel.dot(fwd)).clamp(-half, half);
    let near = side * near.x + fwd * near.y;
    let gap = rel - near;
    let depth = p.radius() - gap.length();
    if depth > 0.0 && rover.pos.y - p.pos.y < p.build.height {
        let n = gap.normalize_or(fwd);
        let out = Vec3::new(n.x, 0.0, n.y);
        let contact = Vec3::new(middle.x + near.x, rover.pos.y, middle.y + near.y);
        let closing = rover.point_vel(contact).dot(out);
        rover.shove(contact, -out * (12_000.0 * depth + 300.0 * closing.max(0.0)).min(5000.0));
        if on_foot && closing > 0.2 && p.speed < 0.1 && p.can_stand(world, p.at() + n * 0.3) {
            // Nudged along: a step back from it, and not a slide.
            balance::sidestep(p, world, n * 0.3, rover.pos);
        } else {
            p.shift(world, n * depth.min(0.8 * dt));
        }
    }
}
