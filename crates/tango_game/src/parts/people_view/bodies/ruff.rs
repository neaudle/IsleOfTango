// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The long fur round a neck, from under the jaw out over the collar, so
//! that a head and its shoulders are one shape and not a ball on a post. It
//! grows out of the neck, and the ends of it go with the four `Bone::Ruff`
//! that `loose` swings.

use super::shape::Form;
use super::{Follows, dress};
use crate::faces::sculpt::{LOCK, Rgb, Skin, ease, hex, lock};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};
use tango_core::noise::rand01;
use tango_core::people::{Build, Extra, Hair, Kind};

/// What it is hung about.
pub const PIVOT: Vec3 = Vec3::new(0.0, 8.95, -0.1);
/// How far the middle of a lock stays off the clothes it lies on.
const LIES: f32 = 0.1;

/// Whether there is any. A fish has fins.
pub fn has(b: &Build) -> bool {
    b.kind != Kind::Fish
}

/// How long it is at the front, the sides and the back.
fn cut(b: &Build) -> [f32; 3] {
    match b.kind {
        Kind::Canine => [1.15, 1.1, 1.0],
        // Short and very thick.
        Kind::Bear => [0.78, 0.95, 0.85],
        // A bib, and little behind.
        Kind::Hare => [0.95, 0.55, 0.4],
        // A mane down the back of the neck.
        Kind::Dragon => [0.42, 0.55, if b.face.hair == Hair::Bare { 0.5 } else { 0.95 }],
        Kind::Fish => [0.0; 3],
    }
}

/// All of it, for a neck that is bone 2 and `Bone::Ruff` counted from `first`.
pub fn sculpt(form: &Form, first: usize) -> (Skin, Vec<Follows>) {
    let (mut skin, mut follows) = (Skin::default(), Vec::new());
    let b = form.b;
    let (fur, pale, hair) = (hex(b.fur), hex(b.pale), hex(b.hair));
    let [front, side, back] = cut(b);
    // No two people have quite the same, and a child has not grown into it.
    let own = ((b.fur ^ b.face.iris) & 0xffff) as i32;
    let full = (0.88 + 0.26 * rand01(own, 3, 81)) * if form.young { 0.72 } else { 1.0 };
    let thick = 0.7 + 0.3 * form.k;
    // Each tier: how many locks, how high and how far out they end, how far they fall.
    // A scarf holds down the lower, and pushes the upper up round the jaw.
    let tiers: &[(usize, f32, f32, f32)] = if matches!(b.extra, Extra::Scarf(_)) { &[(11, 9.2, 1.02, 0.42)] } else { &[(13, 8.86, 1.05, 1.0), (12, 9.14, 1.16, 0.74)] };
    for (tier, (count, high, wide, fall)) in tiers.iter().copied().enumerate() {
        for j in 0..count {
            let odd = |salt: u32| rand01(own + j as i32, tier as i32, salt) - 0.5;
            let a = (j as f32 + 0.5 * (tier % 2) as f32 + 0.3 * odd(82)) / count as f32 * TAU;
            let (sin, cos) = a.sin_cos();
            let out = Vec3::new(sin, 0.0, -cos);
            let lies = side + (if cos > 0.0 { front } else { back } - side) * cos * cos;
            let long = lies * full * (1.0 + 0.36 * odd(83));
            let from = Vec3::new(0.0, high, PIVOT.z);
            let root = from + out * 0.36 * thick;
            let reach = 0.4 + (wide - 0.4) * long.min(1.0).sqrt();
            let mut bend = from - Vec3::Y * 0.04 + out * reach * 0.95 * thick;
            let mut tip = from - Vec3::Y * fall * long + out * (reach + 0.12 * odd(84)) * thick + Vec3::new(cos, 0.0, sin) * 0.24 * odd(85);
            // It lies on the clothes and never goes in under them.
            for _ in 0..16 {
                let sunk = [0.45f32, 0.7, 0.9, 1.0].into_iter().fold(0.0f32, |most, t| {
                    let p = root * (1.0 - t) * (1.0 - t) + bend * 2.0 * t * (1.0 - t) + tip * t * t;
                    most.max(LIES - dress::top(form, p))
                });
                if sunk <= 0.005 {
                    break;
                }
                let off = (out + Vec3::Y * 0.5) * sunk.min(0.3) * 0.6;
                tip += off;
                bend += off * 0.6;
            }
            // Pale at the throat, the coat's own colour round the back; a dragon's is hair there.
            let nape = if b.kind == Kind::Dragon { hair } else { fur };
            let round = ((a + PI).rem_euclid(TAU) - PI).abs();
            let colour: Rgb = pale.lerp(nape, ease(0.85, 1.25, round + 0.25 * odd(86)));
            let broad = 0.35 * thick * (0.75 + 0.35 * long.min(1.0)) * (1.0 + 0.3 * odd(87));
            // Darker where it goes in under the next, so that each lock shows.
            let one = lock(root, bend, tip, broad, 0.42, (out + Vec3::Y * 0.5).normalize(), colour * 0.62, (colour * 1.08).min(Vec3::ONE));
            let deep = first + if out.z > 0.0 { 1 } else { 0 };
            let beside = first + if out.x > 0.0 { 3 } else { 2 };
            for i in 0..one.points.len() {
                let free = ease(0.1, 0.8, (i / LOCK.1) as f32 / LOCK.0 as f32);
                follows.push(([2, deep as u16, beside as u16, 0], [1.0 - free, free * cos * cos, free * sin * sin, 0.0]));
            }
            skin.add(one);
        }
    }
    (skin, follows)
}
