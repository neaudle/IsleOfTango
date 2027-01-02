// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Sat down out of doors (`sitting.rs` says who, where and for how long): on the rim of a hot bath
//! with both feet in it, at a table or on a bench. Getting there is one leg after the other over
//! whatever is in the way, and `crouch` is how far they have got with that: 0 stood outside, 1 sat there.

use super::balance::{Culprit, NECK, SPINE};
use super::*;

/// Seconds to get in, and to get out again.
const IN: f32 = 1.5;
const UP: f32 = 1.1;
/// How far anybody shifts along to make room, m, and how fast, m/s.
const ALONG: f32 = 1.2;
const SHIFTS: f32 = 0.4;

fn ease(k: f32) -> f32 {
    k * k * (3.0 - 2.0 * k)
}

/// One step of sitting there. How far down they mean to be next.
pub(super) fn step(p: &mut Resident, dt: f32) -> f32 {
    p.speed = 0.0;
    let mut was = match p.target {
        Some(Target::Spot(s)) => s,
        _ => {
            p.doing = Doing::Walking;
            return 0.0;
        }
    };
    let to = match p.wanted() {
        Target::Spot(to) if to.act == was.act && to.at.distance(was.at) < ALONG => Some(to.at),
        _ => None,
    };
    if let Some(to) = to.filter(|&to| to != was.at) {
        let from = was.at;
        was.at = from.move_towards(to, SHIFTS * dt);
        p.perch = p.perch.map(|top| top + (was.at - from).extend(0.0).xzy());
        p.target = Some(Target::Spot(was));
    }
    let stays = to.is_some();
    if !stays && p.crouch < 0.03 {
        p.target = None;
        p.doing = Doing::Walking;
        return 0.0;
    }
    sup::step(p, stays, dt);
    p.turn(was.face, dt);
    // Well on to it, with the edge of a bench behind their knees.
    let edge = if was.act == Act::Soak { 0.0 } else { 0.1 };
    let rim = p.perch.map_or(was.at, |top| top.xz().lerp(was.at, edge));
    let at = was.at.lerp(rim, ease(p.crouch));
    (p.pos.x, p.pos.z) = (at.x, at.y);
    (p.crouch + if stays { dt / IN } else { -dt / UP }).clamp(0.0, 1.0)
}

impl Resident {
    /// Sat down, or about to.
    pub fn perched(&self) -> bool {
        matches!(self.act(), Some(Act::Soak | Act::View | Act::Table | Act::Bench))
    }

    /// How far the waving hand has come up from rest.
    pub fn seated_wave(&self) -> f32 {
        ease(((1.8 - self.wave) / 0.28).clamp(0.0, 1.0)) * ease((self.wave / 0.38).min(1.0))
    }

    /// Where all of them is while they sit there or are getting in or out.
    /// `t` is any clock, for what their feet and hands are up to.
    pub fn sat(&self, t: f32) -> Option<Body> {
        if !(self.perched() || self.sat_in()) || self.crouch <= 0.0 {
            return None;
        }
        // How high the seat is, and whether there is an edge to step over.
        let table = self.act() == Some(Act::Table);
        let rim = self.perch.map_or(crate::island::SEAT, |top| top.y - self.pos.y);
        let step = if table || self.act() == Some(Act::Soak) { rim + 0.08 } else { 0.05 };
        let (h, k) = (self.build.height, self.build.bulk);
        let (on, ahead) = (ease(self.crouch), self.forward());
        let right = Vec3::new(-ahead.z, 0.0, ahead.x);
        let up = Vec3::Y;
        // No two of them sit alike. Half lean back on their hands.
        let own = (self.door.x * 0.37 + self.door.y * 0.71 + h * 13.0).fract();
        let back = own > 0.5 && self.carrying.is_none() && !table;
        let t = t + own * 9.0;
        let laugh = self.talk.and_then(|t| t.laugh()).map_or(0.0, |u| (u * 26.0).sin() * 0.05 * (1.0 - u));

        let hips = self.pos + up * (rim + 0.085 * h);
        let sway = 0.02 * (t * 0.5).sin();
        // Right over the table for the pot, and a little way down to meet the spoon.
        let sup = self.supping();
        let leans = sup.map_or(0.0, |s| 0.42 * s.over + 0.07 * s.spoon - 0.24 * s.tip);
        // Shift off the supporting palm before lifting it. Keep the other
        // hand planted and let the weight settle back as the wave dies away.
        let lift = if sup.is_none() { self.seated_wave() } else { 0.0 };
        let rest = if back { -0.2 + 0.24 * lift } else { 0.17 - 0.08 * lift };
        let spine = (up + ahead * (rest + sway + laugh + leans) - right * (0.055 * lift)).normalize();
        let chest = hips + spine * SPINE * h;
        let head = chest + (spine + up).normalize() * NECK * h;
        let telling = self.talk.is_some_and(|t| t.speaking()) && !self.miffed();
        // The top of the table, if there is one.
        let board = self.pos.y + rim + crate::island::plans::TABLE - crate::island::SEAT;
        let resting = |side: f32| {
            if let Some(s) = sup {
                // The bowl in the left hand, held up off the table, and the spoon in the right.
                let mouth = head + (ahead * 0.13 - up * 0.045) * h;
                let bowl = (hips + (ahead * 0.235 - right * 0.035) * h).with_y(board + 0.05 * h).lerp(mouth - (up * 0.05 + ahead * 0.01) * h, s.tip);
                let own = if side < 0.0 {
                    bowl
                } else {
                    let dips = bowl + (right * 0.075 + up * 0.05) * h;
                    dips.lerp(mouth + (right * 0.07 + ahead * 0.03) * h, s.spoon).lerp(bowl + right * 0.09 * h, s.tip)
                };
                let rim = s.pot + up * 0.1 - (s.pot - chest).with_y(0.0).normalize_or_zero() * 0.1;
                own.lerp(rim + right * side * 0.08, s.over)
            } else if telling {
                let beat = t * 2.6 + side;
                chest + (right * side * (0.14 + 0.04 * beat.sin()) + up * (0.05 * (beat * 1.3).sin() - 0.1) + ahead * 0.2) * h
            } else if back {
                hips.with_y(self.pos.y + rim + 0.02) + (right * side * 0.17 * k - ahead * 0.05) * h
            } else if table {
                // Forearms on the top of it.
                let on = hips + (right * side * 0.13 * k + ahead * 0.23) * h;
                on.with_y(board + 0.03)
            } else {
                // Paws on their knees.
                hips + (right * side * 0.09 * k + ahead * 0.17 + up * 0.05) * h
            }
        };
        // Children never keep theirs still. Anybody else has a stir now and then.
        let foot = |side: f32| {
            let kick = if self.young { 0.07 * (t * 5.0 + side * 1.6).sin().max(0.0) } else { 0.03 * (t * 0.9 + side * 1.6).sin().max(0.0) };
            let low = (hips.y - 0.4 * h).max(self.pos.y + 0.04);
            hips.with_y(low + kick) + right * side * 0.058 * h * k + ahead * (0.25 * h + kick)

        };
        let (_, _, swing) = self.wave_motion();
        let high = chest + (right * (0.25 + 0.085 * swing) + up * 0.23 + ahead * 0.10) * h;
        let waving = resting(1.0).lerp(high, lift) + right * (0.24 * lift * (1.0 - lift) * h);
        let sat = [hips, chest, head, resting(-1.0), waving, foot(-1.0), foot(1.0)];

        let stood = {
            let hips = self.pos + up * 0.5 * h;
            let chest = hips + up * SPINE * h;
            let hand = |side: f32| chest + right * side * 0.15 * h * k - up * 0.3 * h;
            let foot = |side: f32| self.pos + right * side * 0.085 * h * k;
            [hips, chest, chest + up * NECK * h, hand(-1.0), hand(1.0), foot(-1.0), foot(1.0)]
        };
        // One foot goes over the rim, and then the other.
        let over = |n: usize| match n {
            5 => ease((self.crouch / 0.65).min(1.0)),
            6 => ease(((self.crouch - 0.35) / 0.65).max(0.0)),
            _ => on,
        };
        let at = std::array::from_fn(|n| {
            let k = over(n);
            let hop = if n >= 5 { (k * std::f32::consts::PI).sin().max(0.0) * step } else { 0.0 };
            stood[n].lerp(sat[n], k) + up * hop
        });
        Some(Body::posed(at, Vec3::ZERO, (ahead - up * spine.dot(ahead)).normalize(), Culprit::Nobody))
    }

    /// The rover had something to do with this.
    pub(crate) fn grateful(&mut self) {
        thanks::say(self);
    }
}
