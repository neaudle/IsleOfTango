// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Long Swing: two pairs of old spars and a mast across the top of them,
//! where the grass drops away below the Bay Road and there is nothing in front but
//! the bay. The ropes are good. The seat has gone (`works.rs`). What it does when
//! it has one, and who comes, is in `swing.rs`.

use crate::people::Put;
use crate::world::{Look, Obstacle, Place, World};
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use std::f32::consts::FRAC_PI_2;

pub const SWING: &str = "The Long Swing";
/// The ground under the seat. It swings out along `OUT`, which is down the hill.
pub const UNDER: Vec2 = Vec2::new(2549.0, 2416.6);
pub const OUT: Vec3 = Vec3::Z;
/// How high the seat hangs over that, and how long the ropes are, m.
pub const SEAT: f32 = 0.62;
const ROPES: f32 = 5.0;
/// From the middle of the seat to each rope, m.
pub const APART: f32 = 0.5;
/// From the middle to the spars at either end of the mast, and how far down the
/// hill and up it they are splayed, m.
pub const SPAN: f32 = 1.75;
pub const SPLAY: f32 = 1.45;
/// How much of a spar there is to walk or drive into, m.
const LOW: f32 = 1.4;

/// Something hung up to go to and fro. `angle` is how far forward it is, radians.
#[derive(Clone, Copy, Debug)]
pub struct Hung {
    pub pivot: Vec3,
    pub long: f32,
}

impl Hung {
    pub fn of(world: &World) -> Option<Hung> {
        world.place_named(SWING)?;
        let pivot = Vec3::new(UNDER.x, world.height(UNDER.x, UNDER.y) + SEAT + ROPES, UNDER.y);
        Some(Hung { pivot, long: ROPES })
    }

    /// Up the ropes, and the way forward from there.
    pub fn up(angle: f32) -> Vec3 {
        Vec3::Y * angle.cos() - OUT * angle.sin()
    }

    pub fn along(angle: f32) -> Vec3 {
        OUT * angle.cos() + Vec3::Y * angle.sin()
    }

    /// The middle of the seat, and how a board lies there: long way across.
    pub fn seat(&self, angle: f32) -> Vec3 {
        self.pivot - Self::up(angle) * self.long
    }

    pub fn lie(angle: f32) -> Quat {
        Quat::from_rotation_x(-angle) * Quat::from_rotation_y(FRAC_PI_2)
    }

    /// Whether this is on the end of the ropes, wherever they have got to.
    pub fn holds(&self, at: Vec3) -> bool {
        (at.x - self.pivot.x).abs() < 0.01 && (at.distance(self.pivot) - self.long).abs() < 0.01
    }

    /// The top and the foot of each spar: `end` and `way` are -1 or 1.
    pub fn spar(&self, world: &World, end: f32, way: f32) -> (Vec3, Vec3) {
        let top = self.pivot + Vec3::X * end * (SPAN - 0.12);
        let foot = self.pivot.xz() + Vec2::new(end * SPAN, way * SPLAY);
        (top, Vec3::new(foot.x, world.height(foot.x, foot.y), foot.y))
    }
}

/// Where the board goes.
pub fn gap(world: &World) -> Vec<Put> {
    Hung::of(world).map(|h| Put { at: h.seat(0.0), stand: h.seat(0.0).xz(), lie: Hung::lie(0.0), fix: 0.0 }).into_iter().collect()
}

pub(super) fn places() -> Vec<Place> {
    // As far as the road it is by.
    vec![Place { name: SWING, pos: UNDER, radius: 12.0 }]
}

/// Where feet have been: down off the road, and to and fro under the seat.
pub(crate) fn worn(world: &World) -> Vec<Vec<Vec2>> {
    if world.place_named(SWING).is_none() {
        return Vec::new();
    }
    let at = |x: f32, z: f32| UNDER + Vec2::new(x, z);
    vec![vec![at(1.6, -7.6), at(2.3, -4.4), at(2.7, -0.6)], vec![at(0.0, -1.5), at(0.0, 1.3)]]
}

/// The lower end of each spar. Everything over that is out of anybody's way.
pub(super) fn built(world: &World) -> Vec<Obstacle> {
    let Some(hung) = Hung::of(world) else { return Vec::new() };
    [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)]
        .into_iter()
        .map(|(end, way)| {
            let (top, foot) = hung.spar(world, end, way);
            let middle = foot + (top - foot) * (LOW * 0.5 / (top.y - foot.y));
            Obstacle { look: Look::Swing, centre: middle, half: Vec3::new(0.09, LOW * 0.5, 0.24), yaw: 0.0, tint: 0 }
        })
        .collect()
}
