// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Somebody and their boat (`boats.rs` says what they do with it, and moves them
//! while they are `Doing::Boating`). On foot they have it by the stem. Aboard they
//! sit with their back to where they are going, and row with all of it.

use super::balance::{Body, Culprit, NECK, SPINE};
use super::*;
use crate::boats::{SEAT, SOLE, TOP, oars};

/// Where in it somebody sits.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Seat {
    /// In the middle, facing the stern, to row.
    Oars,
    /// The same with nothing to do.
    Guest,
    /// Right aft and facing forward, with one hand behind them on the tiller.
    Helm,
}

/// The end of the tiller, in the boat's own frame.
const TILLER: Vec3 = Vec3::new(0.02, 0.86, 1.72);

/// The boat under them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Thwart {
    pub pos: Vec3,
    pub rot: Quat,
    pub vel: Vec3,
    /// How far through a stroke, 0..1, and how far the oars are out, 0..1.
    pub stroke: f32,
    pub out: f32,
    pub seat: Seat,
}

impl Resident {
    pub(crate) fn embark(&mut self) {
        self.path.clear();
        (self.doing, self.talk, self.speed) = (Doing::Boating, None, 0.0);
    }

    /// Back on their own two feet, with nothing more to do here.
    pub(crate) fn disembark(&mut self) {
        self.path.clear();
        self.doing = Doing::Walking;
        (self.body, self.drawn, self.target, self.reach, self.rod) = (None, None, None, None, None);
        self.speed = 0.0;
    }

    /// Off to somewhere else by it.
    pub(crate) fn step_round(&mut self, to: Spot) {
        self.disembark();
        self.drawn = Some(to);
    }

    /// With their hands on it, and walking as it goes: backwards, if `pace` is below 0.
    pub(crate) fn hauls(&mut self, at: Vec3, heading: f32, pace: f32, hands: Option<Vec3>, dt: f32) {
        self.body = None;
        (self.pos, self.heading, self.speed, self.reach) = (at, heading, pace.abs(), hands);
        self.stride += pace * dt;
        let crouch = hands.map_or(0.0, |h| 0.75 * self.stoop(h.y));
        self.crouch += (crouch - self.crouch).clamp(-1.6 * dt, 1.6 * dt);
    }

    pub(crate) fn stands(&self, world: &World) -> [Vec3; 7] {
        balance::stood(self, world)
    }

    /// In their seat, or `on` of the way there from where they stood. `t` is any clock.
    pub(crate) fn sits(&mut self, b: &Thwart, from: Option<([Vec3; 7], f32)>, t: f32) {
        let (h, k) = (self.build.height, self.build.bulk);
        // Up and down the swing of it: forward to begin with and well back at the end.
        let handles = oars(b.stroke, 1.0).map(|(end, blade)| end + (blade - end).normalize_or(Vec3::Y) * 0.07);
        let swing = ((handles[0].z - 0.2) / 0.43).clamp(-1.0, 1.0);
        let lean = 0.08 + b.out * (0.32 * swing - 0.02);
        let steers = b.seat == Seat::Helm;
        // Which way along the boat they face: 1 is the stern.
        let aft = if steers { -1.0 } else { 1.0 };
        let hips = if steers { Vec3::new(-0.2, SEAT + 0.085 * h, 1.36) } else { Vec3::new(0.0, SEAT + 0.085 * h, -0.28) };
        let spine = Vec3::new(0.0, lean.cos(), lean.sin() * aft);
        let chest = hips + spine * SPINE * h;
        let head = chest + (spine + Vec3::Y).normalize() * NECK * h;
        // Facing the stern, their left hand has the oar on the boat's own right.
        let hand = |side: f32| {
            let easy = hips + Vec3::new(-side * aft * 0.09 * h * k, 0.05 * h, aft * 0.17 * h);
            if steers {
                return if side > 0.0 { TILLER } else { easy };
            }
            easy.lerp(handles[(side < 0.0) as usize], b.out)
        };
        let foot = |side: f32| {
            // As far as there is floor, with whoever is in the middle on the other half of it.
            let reach = if steers { 0.36 } else { 0.4 + 0.13 * b.out };
            Vec3::new(hips.x - side * aft * 0.075 * h * k, SOLE + 0.03, hips.z + aft * reach * h)
        };
        let mut at = [hips, chest, head, hand(-1.0), hand(1.0), foot(-1.0), foot(1.0)].map(|v| b.pos + b.rot * v);
        let front = b.rot * Vec3::Z * aft;
        (self.speed, self.crouch, self.reach) = (0.0, 0.0, None);
        self.pos = (b.pos + b.rot * hips).with_y(b.pos.y + SOLE);
        self.heading = heading_to(front.xz());
        if let Some((stood, on)) = from {
            let on = on * on * (3.0 - 2.0 * on);
            let hop = Vec3::Y * (on * std::f32::consts::PI).sin().max(0.0) * 0.6;
            at = std::array::from_fn(|n| stood[n].lerp(at[n], on) + hop);
            self.body = Some(Body::posed(at, b.vel, front, Culprit::Nobody));
            return;
        }
        self.body = Some(Body::posed(at, b.vel, front, Culprit::Nobody));
        // The rod wants to know where they are before they can hold it.
        if let Some(hold) = self.holds_rod(&self.now(0.0)).filter(|h| !h.slung) {
            (at[3], at[4]) = (hold.hands[1], hold.hands[0]);
        }
        if self.wave > 0.0 {
            let right = front.cross(Vec3::Y);
            at[4] = at[1] + (right * (0.2 + 0.07 * (t * 10.0).sin()) + Vec3::Y * 0.24 + front * 0.1) * h;
        }
        self.body = Some(Body::posed(at, b.vel, front, Culprit::Nobody));
    }
}

/// From somebody's hand to the end of a brush, down and out in front of them, m.
pub const BRUSH: Vec2 = Vec2::new(0.09, 0.2);

/// Along the bottom of an upturned one with a brush. How far down they are for it.
pub(super) fn paint(p: &mut Resident, clock: f64) -> f32 {
    let t = (clock / crate::game::TIME_RATE % 3600.0) as f32;
    let right = p.forward().cross(Vec3::Y);
    let up = TOP - 0.05 + BRUSH.y;
    let at = p.pos + p.forward() * (0.84 - BRUSH.x + 0.1 * (t * 0.7).sin()) + right * 0.26 * (t * 2.6).sin() + Vec3::Y * up;
    p.reach = Some(at);
    p.gaze = p.gaze.or(Some(at));
    p.stoop(p.pos.y + up)
}
