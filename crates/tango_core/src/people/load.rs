// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where a thing is while somebody walks about with it. It comes up in front
//! of them as they straighten, and from there goes wherever it is easiest to
//! carry: a board goes on edge under one arm, and the rest is hugged. `people_view` puts hands on it by the same
//! `Hold`.

use super::*;
use crate::cargo::ItemKind;
use std::f32::consts::{FRAC_PI_2, PI};

/// How somebody has hold of a thing on the move. Anything that leaves them a
/// hand free is in the right one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hold {
    /// On edge under one arm, fore and aft.
    Tucked,
    /// In both arms.
    Hugged,
}

/// How quickly what they carry follows them, 1/s.
const FOLLOWS: f32 = 12.0;

impl Item {
    pub fn hold(&self) -> Hold {
        match self.kind {
            ItemKind::Plank | ItemKind::Timber => Hold::Tucked,
            _ => Hold::Hugged,
        }
    }
}

/// How a thing lies in both arms: a long one across them.
pub(super) fn hugged(heading: f32, it: &Item) -> Quat {
    if it.kind == ItemKind::Fish {
        // Back up against their chest, and its side to whoever comes the other way.
        return Quat::from_rotation_y(-FRAC_PI_2 - heading) * Quat::from_rotation_z(1.05);
    }
    Quat::from_rotation_y(if it.spans_rack() { FRAC_PI_2 } else { 0.0 } - heading)
}

/// Where a thing belongs in the hands of somebody bent this far.
fn rides(p: &Resident, it: &Item) -> (Vec3, Quat) {
    let (h, wide, c) = (p.build.height, p.build.bulk * p.build.height, p.crouch);
    // 0 with it still out in front of them, 1 with it where they carry it.
    let k = ((0.5 - c) / 0.45).clamp(0.0, 1.0);
    let up = k * k * (3.0 - 2.0 * k);
    let facing = Quat::from_rotation_y(-p.heading);
    let at = |right: f32, high: f32, ahead: f32| p.pos + facing * Vec3::new(right, high, -ahead);
    let deep = if it.spans_rack() { it.half.x } else { it.half.z };
    let front = at(0.0, (0.55 - 0.24 * c) * h, (0.17 * h).max(0.1 * wide + deep) + 0.12 * c * h);
    match it.hold() {
        Hold::Hugged => (front, hugged(p.heading, it)),
        Hold::Tucked => {
            let side = at(0.16 * wide + 0.025, 0.46 * h + it.half.x, 0.02 * h);
            // Its face to their ribs: up against a wall, that is the side that shows,
            // and a quarter turn past the front of them brings it there.
            let turn = Quat::from_rotation_x(0.07 * up) * Quat::from_rotation_y(FRAC_PI_2 * (1.0 - up)) * Quat::from_rotation_z(FRAC_PI_2 * up);
            (front.lerp(side, up), facing * turn)
        }
    }
}

/// A board is the same end for end, though not back to front: whichever way
/// round takes least turning.
pub(super) fn nearest(it: &Item, to: Quat) -> Quat {
    let other = to * Quat::from_rotation_y(PI);
    if it.hold() == Hold::Tucked && other.dot(it.rot).abs() > to.dot(it.rot).abs() { other } else { to }
}

/// Bring what they are carrying along with them.
pub(super) fn along(p: &Resident, it: &mut Item, dt: f32) {
    if dt <= 0.0 {
        return;
    }
    let ease = 1.0 - (-FOLLOWS * dt).exp();
    let (at, rot) = rides(p, it);
    // Led by as much as the easing leaves it behind, or walking they are inside it.
    let at = at + p.forward() * p.speed / FOLLOWS;
    it.pos = it.pos.lerp(at, ease);
    it.rot = it.rot.slerp(nearest(it, rot), ease);
}

/// The hammer is out this long after a board is up, s, and then lands so many
/// times a second. The last of every group is a look at how it is going.
pub const READY: f32 = 0.35;
pub const BLOWS: f32 = 2.3;
pub const GROUP: i32 = 4;

/// Where the next nail goes in a board they have been nailing up for `t`
/// seconds: as far along to the right as they reach, then to the left.
pub(super) fn nail(p: &Resident, it: &Item, t: f32) -> Vec3 {
    let first = ((t - READY) * BLOWS) as i32 / GROUP % 2 == 0;
    let (h, facing) = (p.build.height, Quat::from_rotation_y(-p.heading));
    let shoulder = p.pos + facing * Vec3::new(0.12, 0.8 - 0.3 * p.crouch, -0.2 * p.crouch) * h;
    let mut long = it.rot * Vec3::Z * (it.half.z - 0.05);
    // One that stands on end is nailed at the top first.
    if long.dot(facing * Vec3::X) + 0.3 * long.y < 0.0 {
        long = -long;
    }
    let long = if first { long } else { -long };
    let face = it.rot * Vec3::Y;
    let out = face * face.dot(shoulder - it.pos).signum() * it.half.y;
    let spot = |n: i32| it.pos + out + long * n as f32 / 8.0;
    // An arm and a hammer.
    (2..=8).rev().map(spot).find(|s| s.distance(shoulder) < 0.47 * h).unwrap_or(spot(2))
}
