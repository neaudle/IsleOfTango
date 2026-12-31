// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How long fur moves: the ruff round a neck (`bodies/ruff.rs`) bounces with
//! every step and goes round after the head it is under, and all of it, the
//! tail as well, stands on end at a fright.

use super::Bone;
use super::bodies::{NAPE, ruff};
use super::loose::{Bob, PANELS, STEP, within};
use bevy::prelude::*;
use std::f32::consts::TAU;
use tango_core::people::{Build, Kind};

#[derive(Default)]
pub struct Fur {
    known: bool,
    /// Where the ends of the ruff have got to.
    ends: Bob,
    /// The way the head last faced, how far the ruff is behind it, and how
    /// fast it is catching up, radians.
    faced: f32,
    behind: Vec2,
    /// How far all of it is on end, and how fast that is changing.
    hackles: Vec2,
}

/// Something sprung to `to`: where it is and how it is going, `dt` later.
fn spring(mut at: Vec2, to: f32, quick: f32, damp: f32, dt: f32) -> Vec2 {
    let steps = (dt / STEP).ceil();
    let h = dt / steps.max(1.0);
    for _ in 0..steps as u32 {
        at.y += ((to - at.x) * quick * quick - at.y * 2.0 * damp * quick) * h;
        at.x += at.y * h;
    }
    at
}

impl Fur {
    /// They have gone `by` since the last picture. It has not, yet.
    pub fn left_behind(&mut self, by: Vec3) {
        self.ends.left_behind(by);
    }

    /// It goes up all at once and a little too far, and takes its time to lie down again.
    pub fn bristle(&mut self, to: f32, dt: f32) {
        self.hackles = if to > self.hackles.x || self.hackles.y > 0.0 {
            spring(self.hackles, to, 32.0, 0.45, dt)
        } else {
            Vec2::new(to + (self.hackles.x - to) * (-2.2 * dt).exp(), 0.0)
        };
    }

    /// How much bigger round than usual a tail with fur on it is.
    pub fn brush(&self, b: &Build) -> Vec3 {
        let much = match b.kind {
            Kind::Canine => 0.55,
            Kind::Hare | Kind::Bear => 0.4,
            Kind::Dragon | Kind::Fish => 0.0,
        };
        let wide = 1.0 + much * self.hackles.x.max(0.0);
        Vec3::new(wide, wide, 1.0)
    }

    /// Lay the ruff on a finished pose. `turn` is the way they face, and
    /// `air` where the air round them is going, m/s.
    pub fn lie(&mut self, b: &Build, turn: Quat, air: Vec3, dt: f32, out: &mut Vec<(Bone, Transform)>) {
        if !ruff::has(b) {
            return;
        }
        let find = |bone: Bone| out.iter().find(|(b, _)| *b == bone).map_or(Transform::IDENTITY, |(_, t)| *t);
        let (torso, nape, head) = (find(Bone::Torso), find(Bone::Nape), find(Bone::Head));
        let deep = 0.1 * b.height;
        // It lies on the shoulders, more than it goes with the neck.
        let lies = nape.rotation.slerp(torso.rotation, 0.7);
        let at = nape.translation + nape.rotation * ((ruff::PIVOT - NAPE) * deep);
        let to = turn * (at - lies * Vec3::Y * deep);
        let nose = turn * head.rotation * Vec3::NEG_Z;
        let facing = (-nose.x).atan2(-nose.z);
        if !self.known {
            (self.known, self.ends, self.faced) = (true, Bob::still(to), facing);
        } else if dt > 0.0 {
            self.ends.step(to, 15.0, 0.35, air, dt);
            // The head goes round first, the fur after it, and then past it.
            self.behind.x += (self.faced - facing + TAU / 2.0).rem_euclid(TAU) - TAU / 2.0;
            self.faced = facing;
            self.behind = spring(self.behind, 0.0, 14.0, 0.4, dt);
        }
        let off = (turn * lies).inverse() * self.ends.off(to) / deep;
        let muzzle = (turn * lies).inverse() * nose;
        // A jaw that comes down presses what is under it flat.
        let pressed = within((-muzzle.y).max(0.0), 0.8);
        let muzzle = muzzle.with_y(0.0).normalize_or_zero();
        let round = Quat::from_rotation_y(within(0.55 * self.behind.x, 0.4));
        for (i, way) in PANELS.into_iter().enumerate() {
            // Left in the air as they come down, all of it flares at once.
            let blown = off.dot(way) + 0.9 * off.y;
            // There is a chest under it: it gives a lot one way and next to nothing the other.
            let lift = within(blown.max(0.12 * blown), 0.75) + 0.6 * self.hackles.x;
            // Whichever of it the nose is over has a jaw on top of it, and keeps out of the eyes.
            let under = (muzzle.dot(way) * 1.3).clamp(0.0, 1.0);
            let lift = within(lift, 1.4 - 1.25 * under) - pressed * under;
            let turned = round * Quat::from_axis_angle(Vec3::NEG_Y.cross(way), lift);
            out.push((Bone::Ruff(i), Transform::from_translation(at).with_rotation(lies * turned)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::bodies::SPINE;
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn a_fright_puts_fur_on_end_at_once_and_it_lies_down_slowly() {
        let mut fur = Fur::default();
        let mut most = 0.0f32;
        for _ in 0..9 {
            fur.bristle(1.0, DT);
            most = most.max(fur.hackles.x);
        }
        assert!((1.05..1.4).contains(&most), "{most} in the first moment");
        for _ in 0..30 {
            fur.bristle(0.0, DT);
        }
        assert!((0.2..0.7).contains(&fur.hackles.x), "half a second on it is at {}", fur.hackles.x);
        for _ in 0..240 {
            fur.bristle(0.0, DT);
        }
        assert!(fur.hackles.x.abs() < 0.01);
    }

    #[test]
    fn a_ruff_lies_still_goes_round_after_the_head_and_flares_at_a_landing() {
        let game = tango_core::game::Game::new(42);
        let b = game.people[tango_core::island::MARO].build;
        let u = 0.1 * b.height;
        let mut fur = Fur::default();
        let mut lie = |yaw: f32, up: f32| {
            let mut out = vec![
                (Bone::Torso, Transform::from_translation(SPINE * u + Vec3::Y * up)),
                (Bone::Nape, Transform::from_translation(NAPE * u + Vec3::Y * up)),
                (Bone::Head, Transform::from_xyz(0.0, 9.6 * u + up, 0.0).with_rotation(Quat::from_rotation_y(yaw))),
            ];
            fur.lie(&b, Quat::IDENTITY, Vec3::ZERO, DT, &mut out);
            out.iter().find(|(bone, _)| *bone == Bone::Ruff(0)).unwrap().1.rotation
        };
        for _ in 0..60 {
            assert!(lie(0.0, 0.3).angle_between(Quat::IDENTITY) < 1e-3);
        }
        assert!(lie(0.9, 0.3).angle_between(Quat::IDENTITY) > 0.2);
        let last = (0..240).map(|_| lie(0.9, 0.3)).last().unwrap();
        assert!(last.angle_between(Quat::IDENTITY) < 0.01);
        // Down 0.3 m in a tenth of a second, and stopped.
        let most = (0..30).map(|n| lie(0.9, (0.3 - 0.05 * n as f32).max(0.0)).angle_between(Quat::IDENTITY)).fold(0.0, f32::max);
        assert!((0.2..0.8).contains(&most), "{most}");
    }
}
