// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! An umbrella in Chompy's mouth, and all the wind there is in it.
//!
//! It has the handle, so what the cloth catches pulls on the rover there. There
//! is one rule: the push comes of how the air goes past the canopy, whether it is
//! the wind that moves or the rover. So it is a brake at speed, a sail with the wind
//! behind (on floats above all), and it lets the rover down gently off anything high.
//! More than the ribs will bear and it is inside out, and good for little until it
//! has been shut and put up again.
//!
//! There is one, and it came with the rover.

use crate::arm::Held;
use crate::cargo::{Item, ItemKind};
use crate::chompy::Task;
use crate::game::Game;
use crate::rover::STEP;
use crate::world::World;
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};

/// The rover's own.
pub const TAG: &str = "umbrella-rover";
/// Where it lies to begin with: in the depot yard, in front of the rover.
pub const LIES: (Vec2, f32) = (Vec2::new(2597.6, 2373.3), 0.7);

/// Along the shaft from the middle of the ball it rolls as, m: down to the
/// end of the handle, up to the rim, and up to the crown.
pub const HANDLE: f32 = 0.64;
pub const RIM: f32 = 0.16;
pub const CROWN: f32 = 0.38;
/// Half as wide as it is open, m.
pub const SPAN: f32 = 0.62;

/// Half the density of air times how much cloth there is, kg/m.
const CLOTH: f32 = 0.72;
/// How much of the air it stops from the inside, over the crown and along the cloth.
const CUPS: f32 = 1.4;
const SHEDS: f32 = 0.5;
const SKIMS: f32 = 0.12;
/// How much of that is left once it is inside out.
const TURNED: f32 = 0.18;
/// Air into the cup that the ribs begin to give in, m/s, and how much more of
/// it for how long has them over, m. They go before a rover stood side on would.
const BEARS: f32 = 8.8;
const GIVES: f32 = 0.16;
/// How far over it is blown for each m/s, next to being held straight up.
const LEANS: f32 = 0.2;
/// A pull along the way it rolls that the motor lets the wheels run with, N.
const RUNS: f32 = 6.0;
/// Shut: half as long, half as thick, and how far its middle is towards the
/// handle from what it turns about open, m.
const LONG: f32 = 0.53;
const THICK: f32 = 0.055;
const BACK: f32 = 0.105;
/// The least a ball it is while it is on its way up, m.
const LEAST: f32 = 0.12;
/// Afloat this far from the rover, somebody finds it and takes it back to the depot, m.
const ADRIFT: f32 = 120.0;

/// From an open one's own axes to a shut one's: the shaft is up the one and
/// along the other, so that a shut one is handled as a board is.
pub fn laid() -> Quat {
    Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)
}

/// From the middle of a shut one to what it turns about open, in its own axes.
pub const SLID: Vec3 = Vec3::new(0.0, 0.0, BACK);

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Canopy {
    /// The one in the claw is to be up.
    pub open: bool,
    /// Which that is.
    has: Option<usize>,
    /// Where its crown points.
    lean: Vec3,
    strain: f32,
    /// How far up it is and how far inside out, 0..1.
    up: f32,
    flip: f32,
}

impl Canopy {
    /// How far up it is, and how far inside out.
    pub fn cloth(&self) -> (f32, f32) {
        (self.up, self.flip)
    }

    pub(crate) fn follow(mut self, moves: &crate::game::save::since::Moves, held: Option<usize>) -> Self {
        self.has = self.has.and_then(|i| moves.item(i)).filter(|&i| Some(i) == held);
        if self.has.is_none() {
            self.open = false;
            self.strain = 0.0;
        }
        self
    }

    pub(crate) fn untouched(&self) -> bool {
        *self == Canopy::default()
    }
}

/// Shut: a stick, and not a ball.
pub fn furled(it: &Item) -> bool {
    it.kind == ItemKind::Umbrella && it.half.x < 0.1
}

fn furl(it: &mut Item) {
    it.pos -= it.rot * Vec3::Y * BACK;
    it.rot *= laid().inverse();
    it.half = Vec3::new(THICK, THICK, LONG);
}

fn unfurl(it: &mut Item) {
    it.pos += it.rot * SLID;
    it.rot *= laid();
    it.half = ItemKind::Umbrella.build().0;
}

/// The rover's own, lying shut on the ground.
pub(crate) fn lying(world: &World) -> Item {
    let (at, yaw) = LIES;
    let pos = Vec3::new(at.x, world.height(at.x, at.y) + THICK + 0.005, at.y);
    let mut it = Item::at(ItemKind::Umbrella, pos, Quat::from_rotation_y(yaw));
    it.half = Vec3::new(THICK, THICK, LONG);
    it.tagged(TAG)
}

/// What air going past at `air` does to one with its crown towards `crown`, N.
pub fn push(air: Vec3, crown: Vec3, up: f32, flip: f32) -> Vec3 {
    let into = air.dot(crown);
    let cup = if into > 0.0 { CUPS } else { SHEDS };
    let along = air - crown * into;
    let caught = crown * (into * into.abs() * cup) + along * (air.length() * SKIMS);
    caught * (CLOTH * up * up * (1.0 - (1.0 - TURNED) * flip))
}

/// The wind has one that nobody is holding: along the ground, with a hop in
/// the gusts, and round to lie on its rim and its handle when it is let.
fn bowl(it: &mut Item, world: &World, blow: Vec2, dt: f32) {
    let rel = blow - it.vel.xz();
    let push = (rel * rel.length() * 0.3).clamp_length_max(6.5);
    let hard = push.dot(blow.normalize_or_zero()).max(0.0);
    if hard > 0.7 {
        it.wake();
    }
    if it.asleep {
        return;
    }
    it.vel += Vec3::new(push.x, 0.24 * hard, push.y) * dt;
    if it.pos.y - world.height(it.pos.x, it.pos.z) < it.half.y + 0.1 {
        let down = it.rot.inverse() * -world.normal(it.pos.x, it.pos.z);
        // Which way down is when it lies along the line from rim to handle.
        let round = Vec3::new(down.x, 0.0, down.z).normalize_or(Vec3::X) * 0.79;
        let turn = it.rot * Vec3::new(round.x, -0.613, round.z).cross(down);
        it.ang += (turn * 26.0 - it.ang * 1.6) * dt;
    }
}

fn toward(from: f32, to: f32, by: f32) -> f32 {
    from + (to - from).clamp(-by, by)
}

impl Game {
    /// The umbrella in the claw, if that is what is in it.
    pub fn has_umbrella(&self) -> Option<usize> {
        self.arm.held.map(|h| h.item).filter(|&i| self.items.get(i).is_some_and(|it| it.kind == ItemKind::Umbrella))
    }

    /// Which way the air moves over a spot, m/s: `still` of it always, and `gusts` more now and then.
    fn breeze(&self, at: Vec2, still: f32, gusts: f32) -> Vec2 {
        if self.world.hall_at(at).is_some() {
            return Vec2::ZERO;
        }
        self.weather.wind(self.clock) * (still + gusts * self.weather.gust(self.clock, at))
    }

    /// Before the rover moves: what an umbrella has to say about it.
    pub(crate) fn step_canopy(&mut self) {
        self.blow_away();
        let (Some(i), Some(mut held)) = (self.has_umbrella(), self.arm.held) else {
            if let Some(it) = self.canopy.has.and_then(|i| self.items.get_mut(i)).filter(|it| !furled(it)) {
                it.half = ItemKind::Umbrella.build().0;
            }
            (self.canopy.has, self.canopy.open, self.canopy.strain) = (None, false, 0.0);
            return;
        };
        let (mut up, mut flip) = self.canopy.cloth();
        if self.canopy.has != Some(i) {
            let it = &self.items[i];
            self.canopy.has = Some(i);
            self.canopy.open = !furled(it);
            self.canopy.strain = 0.0;
            self.canopy.lean = it.rot * if furled(it) { Vec3::Z } else { Vec3::Y };
        }
        if matches!(self.arm.chompy.task, Task::Lay(_)) {
            self.canopy.open = false;
        }
        let open = self.canopy.open;
        up = if open { toward(up, 1.0, 5.0 * STEP) } else { toward(up, 0.0, 7.0 * STEP) };
        let it = &mut self.items[i];
        if open == furled(it) && (open || up == 0.0) {
            // The same thing in the same place, by other axes.
            let grip = it.pos + it.rot * Vec3::from(held.anchor);
            if open {
                self.canopy.lean = it.rot * Vec3::Z;
                unfurl(it);
            } else {
                furl(it);
                flip = 0.0;
            }
            held.anchor = (it.rot.inverse() * (grip - it.pos)).to_array();
            held.rel = (self.arm.claw_rot(&self.rover).inverse() * it.rot).normalize().to_array();
        }
        // By the handle while it is up, and by the middle to be put down, once
        // it is level and the end of it is clear of the lid.
        let from = Vec3::from(held.anchor);
        let to = match furled(it) {
            true if (it.rot * Vec3::Z).dot(self.rover.up()).abs() > 0.35 => from,
            true => Vec3::ZERO,
            false => Vec3::NEG_Y * (HANDLE - 0.06),
        };
        let anchor = from + (to - from).clamp_length_max(2.4 * STEP);
        held.anchor = anchor.to_array();
        if !furled(it) {
            // It takes up no more room than there is over the claw.
            it.half = Vec3::splat((anchor.length() * 0.8).clamp(LEAST, ItemKind::Umbrella.build().0.x));
            let hub = it.pos + it.rot * Vec3::Y * RIM.midpoint(CROWN);
            let blows = self.breeze(hub.xz(), 0.62, 0.78);
            let air = Vec3::new(blows.x, 0.0, blows.y) - self.rover.point_vel(hub);
            self.hang(&mut held, air);
            let crown = self.items[i].rot * Vec3::Y;
            flip = self.give(air.dot(crown), up, flip);
            let force = push(air, crown, up, flip);
            let grip = self.arm.grip(&self.rover);
            let r = &mut self.rover;
            r.shove(grip, force);
            let pace = r.speed();
            if r.throttle.abs() < 0.02 && pace.abs() > 0.4 && force.dot(r.forward()) * pace.signum() > RUNS {
                r.hauled = true;
            }
        }
        self.arm.held = Some(held);
        (self.canopy.up, self.canopy.flip) = (up, flip);
    }

    /// Turn the claw's hold on it until it streams with the air.
    fn hang(&mut self, held: &mut Held, air: Vec3) {
        let blown = Vec3::Y + air * LEANS;
        let crown = blown.with_y(blown.y.max(0.35)).normalize();
        let lean = &mut self.canopy.lean;
        *lean = lean.lerp(crown, 1.0 - (-9.0 * STEP).exp()).normalize_or(Vec3::Y);
        let want = Quat::from_rotation_arc(Vec3::Y, *lean) * Quat::from_rotation_y(-self.rover.heading());
        held.rel = (self.arm.claw_rot(&self.rover).inverse() * want).normalize().to_array();
    }

    /// The ribs, with air going into the cup this fast.
    fn give(&mut self, into: f32, up: f32, flip: f32) -> f32 {
        let c = &mut self.canopy;
        c.strain = if up < 1.0 { 0.0 } else { (c.strain + (into - BEARS).max(-2.0) * STEP).max(0.0) };
        if flip > 0.0 || c.strain > GIVES { toward(flip, 1.0, 9.0 * STEP) } else { 0.0 }
    }

    /// The rover's own, let go of while it was up.
    fn blow_away(&mut self) {
        let Some(i) = self.items.iter().rposition(|it| it.tag == TAG) else { return };
        if self.items[i].asleep && self.canopy.up == 0.0 || self.arm.held.is_some_and(|h| h.item == i) {
            return;
        }
        let at = self.items[i].pos;
        if self.world.water_level(at.x, at.z) > at.y - 0.5 && at.distance(self.rover.pos) > ADRIFT {
            let back = lying(&self.world);
            self.items[i].half = back.half;
            self.items[i].stand(back.pos, back.rot);
            (self.canopy.up, self.canopy.flip) = (0.0, 0.0);
        }
        if !furled(&self.items[i]) {
            // There is less of it along the ground than off it, or up on the rack.
            let low = at.y - self.world.height(at.x, at.z) < 0.6;
            let blows = if low { self.breeze(at.xz(), 0.2, 0.55) } else { self.breeze(at.xz(), 0.62, 0.78) };
            bowl(&mut self.items[i], &self.world, blows, STEP);
        }
    }
}
