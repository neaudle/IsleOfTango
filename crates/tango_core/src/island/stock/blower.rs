// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The drive blower somebody left at the Halfway Hut (`kit.rs`). It lies
//! by the charging post, where a cooler comes off the first half of the
//! climb with a hot drive and the hard part of the road still above it.

use super::*;
use crate::world::Look;
use glam::{Vec3, Vec3Swizzles};

pub(super) fn things(world: &World) -> Vec<Item> {
    let hut = crate::island::HUT_AT;
    let post = world.obstacles.iter().filter(|o| o.look == Look::Charger).min_by(|a, b| a.centre.xz().distance(hut).total_cmp(&b.centre.xz().distance(hut)));
    // Beside the post, clear of where a rover parks to charge.
    let (at, yaw) = post.map_or((hut, 0.0), |post| (post.centre.xz() + post.dir_to_world(Vec3::new(0.75, 0.0, 0.1)).xz(), post.yaw));
    vec![on(world, ItemKind::Blower, at.x, at.y, 0.6 - yaw).tagged("kit-blower")]
}
