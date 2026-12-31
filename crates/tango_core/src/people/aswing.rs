// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Somebody on a swing, coming off one, or behind it with both hands out
//! (`swing.rs` says who and when, and moves them while they are `Doing::Swinging`).

use super::balance::{Body, Culprit, NECK, SPINE};
use super::*;
use crate::island::swing::{APART, Hung, OUT, SEAT};
use crate::rover::GRAVITY;

/// How it is going, for whoever is on it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ropes {
    pub hung: Hung,
    pub angle: f32,
    pub rate: f32,
    /// How far it goes either way, radians.
    pub reach: f32,
}

impl Ropes {
    pub fn vel(&self) -> Vec3 {
        Hung::along(self.angle) * (self.rate * self.hung.long)
    }

    /// 1 on the way through the bottom of it going forward, -1 coming back.
    fn beat(&self) -> f32 {
        let most = (GRAVITY / self.hung.long).sqrt() * self.reach.max(0.12);
        (self.rate / most).clamp(-1.0, 1.0)
    }
}

impl Resident {
    pub(crate) fn takes_hold(&mut self) {
        self.path.clear();
        (self.doing, self.talk, self.speed, self.wave) = (Doing::Swinging, None, 0.0, 0.0);
    }

    pub(crate) fn chuckles(&mut self) {
        self.laugh = self.laugh.max(1.2);
    }

    /// Where all of them is on the seat, `place` to one side of the middle of it, m.
    /// They lean back and throw their legs out going forward, and fold up coming back.
    fn seated_on(&self, r: &Ropes, place: f32) -> ([Vec3; 7], Vec3) {
        let (h, k) = (self.build.height, self.build.bulk);
        let (up, ahead) = (Hung::up(r.angle), Hung::along(r.angle));
        let right = ahead.cross(up);
        let keen = (r.reach / 0.45).min(1.0);
        let beat = r.beat() * keen;
        let lean = 0.06 + 0.4 * beat;
        let seat = r.hung.seat(r.angle) + right * place;
        let hips = seat + up * (0.02 + 0.085 * h);
        let spine = (up * lean.cos() - ahead * lean.sin()).normalize();
        let chest = hips + spine * SPINE * h;
        let head = chest + (spine + Vec3::Y * 0.7).normalize() * NECK * h;
        let hand = |side: f32| {
            if place != 0.0 && side * place < 0.0 {
                // Two of them: that one is round the other's back.
                return hips + right * side * 0.15 * h * k + spine * 0.17 * h - ahead * 0.07 * h;
            }
            r.hung.seat(r.angle) + right * side * APART + up * (0.38 * h)
        };
        // Legs out in front, or under the seat as far as there is room for them.
        let out = 0.5 + 0.5 * beat;
        let room = SEAT + 0.085 * h - 0.1;
        let foot = |side: f32| {
            let down = ((0.42 - 0.3 * out) * h).min(room);
            hips + right * side * 0.065 * h * k + ahead * (0.16 + 0.26 * out) * h - up * down
        };
        let front = (ahead * lean.cos() + up * lean.sin()).normalize();
        ([hips, chest, head, hand(-1.0), hand(1.0), foot(-1.0), foot(1.0)], front)
    }

    /// On it, or `on` of the way there from how they stood.
    pub(crate) fn swings(&mut self, world: &World, r: &Ropes, place: f32, from: Option<([Vec3; 7], f32)>) {
        let (mut at, front) = self.seated_on(r, place);
        if let Some((stood, on)) = from {
            let on = on * on * (3.0 - 2.0 * on);
            at = std::array::from_fn(|n| stood[n].lerp(at[n], on));
        }
        (self.speed, self.crouch, self.reach, self.gaze) = (0.0, 0.0, None, None);
        self.pos = Vec3::new(at[0].x, world.height(at[0].x, at[0].z), at[0].z);
        self.heading = heading_to(OUT.xz());
        self.body = Some(Body::posed(at, r.vel(), front, Culprit::Nobody));
    }

    /// Let go of it, at whatever it was doing, and in the air. False once they are down.
    pub(crate) fn flies(&mut self, world: &World, vel: &mut Vec3, t: f32, dt: f32) -> bool {
        let Some(b) = self.body else { return false };
        let h = self.build.height;
        vel.y -= GRAVITY * dt;
        let hips = b.pelvis() + *vel * dt;
        let right = OUT.cross(Vec3::Y);
        // Arms flung up, and feet coming round under them to land on.
        let spine = (Vec3::Y + OUT * 0.12).normalize();
        let chest = hips + spine * SPINE * h;
        let hand = |side: f32| chest + right * side * 0.3 * h + Vec3::Y * 0.2 * h;
        let foot = |side: f32| hips + right * side * 0.09 * h + OUT * 0.07 * h - Vec3::Y * 0.46 * h;
        let star = [hips, chest, chest + Vec3::Y * NECK * h, hand(-1.0), hand(1.0), foot(-1.0), foot(1.0)];
        let was = b.all();
        let ease = 1.0 - (-7.0 * dt).exp();
        let at: [Vec3; 7] = std::array::from_fn(|n| if n == 0 { hips } else { (was[n] + *vel * dt).lerp(star[n], ease) });
        let low = at[5].y.min(at[6].y).min(hips.y - 0.3 * h);
        self.pos = Vec3::new(hips.x, world.height(hips.x, hips.z), hips.z);
        self.body = Some(Body::posed(at, *vel, OUT, Culprit::Nobody));
        low > self.pos.y || t < 0.1
    }

    /// Down on both feet, and whether they stay up is between those and how fast they were going.
    pub(crate) fn lands(&mut self, world: &World, vel: Vec3) {
        balance::unbalance(self, world, Vec2::ZERO, vel.xz() * 0.12, Culprit::Nobody);
        self.after = Some(Doing::Cheering(0.0));
    }

    /// Lost hold of the ropes altogether.
    pub(crate) fn hurled(&mut self, vel: Vec3) {
        if let Some(b) = self.body {
            self.body = Some(Body::posed(b.all(), vel, b.front, Culprit::Nobody));
        }
        self.doing = Doing::Sprawled(0.0);
    }
}
