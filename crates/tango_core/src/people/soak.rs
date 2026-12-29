// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A bath at the hot spring (`spring`). Somebody whose day has them there
//! wades in from the edge, sits down on the ledge under the water with their
//! back to the rim, and stays until it is time to go or the pool goes cold.
//! A cold pool is nobody's idea of an evening: until it is warm they carry on
//! with whatever they did before there was one.

use super::*;

/// How far in from the edge they go before they sit down, m, and how fast.
const IN: f32 = 1.9;
const WADE: f32 = 0.5;
/// How far over the water they have their eyes when they are sat in it, m.
const EYES: f32 = 0.3;

/// The ledge has a place worn in it for everybody: how much lower than the
/// bottom there they sit, to be in it up to the shoulders.
fn dip(p: &Resident, bottom: f32, level: f32) -> f32 {
    (bottom + company::face(p).y - p.pos.y - level - EYES).clamp(0.0, 0.4) * p.seat
}

impl Resident {
    /// Sat in it up to the shoulders.
    pub fn soaking(&self) -> bool {
        self.bathing() && self.seat > 0.9
    }

    /// Dressed for the water: on the way in, in it or on the way out.
    pub fn bathing(&self) -> bool {
        matches!(self.doing, Doing::Soaking(_))
    }
}

/// Whether they are far enough in to sit down, and mean to.
pub(super) fn sits(p: &Resident) -> bool {
    matches!(p.doing, Doing::Soaking(t) if t >= IN) && !p.leaving
}

/// Off the edge and in.
pub(super) fn start(p: &mut Resident) {
    p.dip = p.at();
    p.leaving = false;
    p.doing = Doing::Soaking(0.0);
}

/// Sat in it already, for an hour at which their day has them there.
pub(super) fn settle(p: &mut Resident, world: &World) {
    let Some(spring) = &world.spring else { return };
    start(p);
    p.doing = Doing::Soaking(IN);
    p.seat = 1.0;
    let at = p.dip + (spring.plan.pool - p.dip).normalize_or(Vec2::Y) * IN;
    let bottom = world.height(at.x, at.y);
    p.pos = Vec3::new(at.x, bottom - dip(p, bottom, spring.level), at.y);
}

/// `t` is how far in they are.
pub(super) fn step(p: &mut Resident, world: &World, stays: bool, t: f32, dt: f32) {
    p.speed = 0.0;
    let Some(spring) = &world.spring else {
        p.doing = Doing::Walking;
        return;
    };
    if !stays && !p.leaving {
        p.leaving = true;
        if !spring.warm() {
            // Somebody has let it go cold.
            p.shrug = 1.9;
        }
    }
    let into = (spring.plan.pool - p.dip).normalize_or(Vec2::Y);
    let on = if !p.leaving {
        p.turn(heading_to(into), dt * 0.6);
        if t < IN { WADE } else { 0.0 }
    } else if p.seat > 0.05 || p.turn(heading_to(-into), dt * 0.6).abs() > 0.4 {
        0.0
    } else {
        -WADE
    };
    let t = (t + on * dt).min(IN);
    if t <= 0.0 {
        p.doing = Doing::Walking;
        p.target = None;
        p.leaving = false;
        return;
    }
    p.speed = on.abs();
    p.stride += p.speed * dt;
    let at = p.dip + into * t;
    let bottom = world.height(at.x, at.y);
    p.pos = Vec3::new(at.x, bottom - dip(p, bottom, spring.level), at.y);
    p.doing = Doing::Soaking(t);
}
