// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A pulsejet along each flank: a pipe with a fire in it. It pushes on the
//! rover itself and not through the tyres, so it does not care what they
//! stand on, or whether they stand on anything.
//!
//! All there is to know about them is how hot they are, and the pipes show it.
//! They heat for as long as they burn. Too hot, they go out, and will not
//! light again until they have cooled. Air going by cools them, wet ground a
//! little more, and water all at once, but they do not burn under it.
//!
//! What comes out of the back is a gale a few metres long (`Rover::blast`),
//! and `Game::blow_about` has what that does to whatever is in it.

use super::{Controls, Rover};
use crate::game::Game;
use crate::hearing::hidden;
use crate::people::balance;
use glam::{Vec2, Vec3, Vec3Swizzles};

/// How far out to either side the pipes are, how far back their mouths, and
/// how far down behind they point, m and radians.
pub const OUT: f32 = 0.425;
pub const MOUTH: f32 = 0.46;
pub const TILT: f32 = 0.12;
/// Seconds from cold to too hot.
const HEATS: f32 = 4.0;
/// How fast they lose it standing in the dry, for each m/s of air, on soaked
/// ground and under water, a second.
const COOLS: f32 = 0.06;
const AIRED: f32 = 0.006;
const DAMP: f32 = 0.04;
const QUENCHED: f32 = 1.2;
/// Cool enough to light again, once they have gone out.
const RELIGHTS: f32 = 0.35;
/// Past this they cough, and that is the warning.
const COUGHS: f32 = 0.8;
/// Full on and out again, a second.
const CATCHES: f32 = 7.0;
const DIES: f32 = 12.0;
/// How much of the inside pipe the wheel closes.
const STEERS: f32 = 0.16;

/// How far behind the mouths there is anything to feel, m, how wide that is
/// there and at the end, and how fast it comes out, m/s.
const REACH: f32 = 5.0;
const NARROW: f32 = 0.22;
const SPREADS: f32 = 0.3;
const BLOWS: f32 = 26.0;
/// Half the density of air, and a bit for the flat side of things.
const DRAG: f32 = 0.75;
/// Nothing is thrown harder than this, m/s².
const HURLS: f32 = 45.0;
/// Air slower than this only ruffles somebody, m/s, and what a faster one
/// leaves them with.
const RUFFLES: f32 = 8.0;
const BOWLS: f32 = 0.085;

impl Rover {
    /// How hot the pipes are: 0 cold .. 1 too hot to burn.
    pub fn heat(&self) -> f32 {
        self.heat
    }

    /// How much of a fire there is in them, 0..1.
    pub fn alight(&self) -> f32 {
        self.fire
    }

    /// They got too hot, and have still to cool down.
    pub fn choked(&self) -> bool {
        self.choked
    }

    /// Light them, keep them going or let them cool, for a step.
    pub(super) fn burn(&mut self, input: &Controls, wet: f32, dt: f32) {
        if self.spec.jets == 0.0 {
            (self.heat, self.fire, self.choked) = (0.0, 0.0, false);
            return;
        }
        let under = self.swimming();
        let on = input.jets && !self.choked && !under;
        self.fire = if on { (self.fire + CATCHES * dt).min(1.0) } else { (self.fire - DIES * dt).max(0.0) };
        let loses = COOLS + AIRED * self.vel.length() + DAMP * wet + if under { QUENCHED } else { 0.0 };
        self.heat = (self.heat + (self.fire / HEATS - loses * (1.0 - self.fire)) * dt).clamp(0.0, 1.0);
        self.choked = if self.choked { self.heat > RELIGHTS } else { self.heat >= 1.0 };
    }

    /// How much of what they can do they are doing, 0..1. They miss a beat now
    /// and then once they are nearly too hot.
    pub fn roars(&self) -> f32 {
        let beat = ((self.heat * 90.0).sin() * 0.5 + 0.5) * ((self.heat - COUGHS) / (1.0 - COUGHS)).clamp(0.0, 1.0);
        self.fire * (1.0 - 0.55 * beat)
    }

    /// What each pipe pushes with just now, N, the left one first.
    fn thrusts(&self) -> [f32; 2] {
        let each = self.spec.jets * 0.5 * self.roars();
        let turn = (self.steer / self.full_lock()).clamp(-1.0, 1.0) * STEERS;
        [each * (1.0 + turn.min(0.0)), each * (1.0 - turn.max(0.0))]
    }

    /// Which way they push, in the rover's own frame: on, and a little up.
    fn drives(&self) -> Vec3 {
        Vec3::new(0.0, TILT.sin(), -TILT.cos())
    }

    /// Before a step. They hang level with the balance point, so that off the
    /// ground the nose stays where it was pointed.
    pub(super) fn thrust(&mut self) {
        if self.fire == 0.0 {
            return;
        }
        let way = self.rot * self.drives();
        for (side, push) in [-1.0, 1.0].into_iter().zip(self.thrusts()) {
            let at = self.pos + self.rot * (self.spec.balance + Vec3::X * side * OUT);
            self.shove(at, way * push);
        }
    }

    /// The mouth of each pipe, and which way it blows.
    pub fn mouths(&self) -> [(Vec3, Vec3); 2] {
        let way = -self.drives();
        [-1.0, 1.0].map(|side| (self.pos + self.rot * (self.spec.balance + Vec3::X * side * OUT + way * MOUTH), self.rot * way))
    }

    /// How fast the air goes at `p` for what comes out of the pipes, m/s.
    pub fn blast(&self, p: Vec3) -> Vec3 {
        if self.fire == 0.0 {
            return Vec3::ZERO;
        }
        let from = |(mouth, way): (Vec3, Vec3)| {
            let along = (p - mouth).dot(way);
            if !(0.0..REACH).contains(&along) {
                return Vec3::ZERO;
            }
            let aside = (p - mouth - way * along).length() / (NARROW + SPREADS * along);
            way * (BLOWS * self.fire * (1.0 - along / REACH) * (1.0 - aside * aside).max(0.0))
        };
        // They run into one another, so there is nowhere to stand between them.
        let [a, b] = self.mouths().map(from);
        (a + b).clamp_length_max(BLOWS)
    }
}

impl Game {
    /// Before the rover moves: loose things and people behind lit pipes.
    pub(crate) fn blow_about(&mut self) {
        if self.rover.fire == 0.0 {
            return;
        }
        let near = REACH + 2.0;
        let from = self.rover.pos;
        for i in 0..self.items.len() {
            let it = &self.items[i];
            if it.carried || it.pos.distance_squared(from) > near * near || self.aboard(i) {
                continue;
            }
            let blows = self.rover.blast(it.pos);
            if blows.length() < 2.0 || hidden(&self.world, it.pos + Vec3::Y * 0.05, from) {
                continue;
            }
            let it = &mut self.items[i];
            let rel = blows - it.vel;
            // About as much of it as faces the wind, whichever way it lies.
            let h = it.half;
            let area = 4.0 * (h.x * h.y + h.y * h.z + h.z * h.x) / 3.0;
            let push = (rel * rel.length() * DRAG * area).clamp_length_max(it.mass * HURLS);
            let above = it.pos + Vec3::Y * it.half.min_element() * 0.4;
            // What it lies on holds it until there is enough of this.
            if !it.asleep || push.length() > it.mass * 1.5 {
                it.shove(above, push);
            }
        }
        for p in &mut self.people {
            if !p.outdoors() || p.pos.distance_squared(from) > near * near {
                continue;
            }
            // It comes out low, and catches whatever of them is lowest.
            let low = [0.15, 0.45].map(|high| self.rover.blast(p.pos + Vec3::Y * high * p.build.height));
            let blows = if low[0].length_squared() > low[1].length_squared() { low[0] } else { low[1] };
            let push: Vec2 = blows.xz() * BOWLS;
            if blows.length() > RUFFLES && !hidden(&self.world, p.pos + Vec3::Y * 0.4, from) {
                balance::blown(p, &self.world, push);
            }
        }
    }
}
