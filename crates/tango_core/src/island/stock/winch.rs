// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The line winch kept at the Halfway Hut for whoever needs it (`winch.rs`).
//! It lies in front of the bench, across the yard from the charging post,
//! where somebody coiled its cord and left it.

use super::*;
use crate::world::Look;
use glam::{Vec3, Vec3Swizzles};

pub(super) fn things(world: &World) -> Vec<Item> {
    let hut = crate::island::HUT_AT;
    let bench = world.obstacles.iter().filter(|o| o.look == Look::Bench).min_by(|a, b| a.centre.xz().distance(hut).total_cmp(&b.centre.xz().distance(hut)));
    let (at, yaw) = bench.map_or((hut, 0.0), |bench| (bench.centre.xz() + bench.dir_to_world(Vec3::new(0.0, 0.0, bench.half.z + 0.45)).xz(), bench.yaw));
    vec![on(world, ItemKind::Winch, at.x, at.y, 0.3 - yaw).tagged("kit-winch")]
}
