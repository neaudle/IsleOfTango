// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The diff locks that came off Ramsfold's old field buggy (`kit.rs`). They lie
//! by the hamlet's charging post, for whoever has the spanners to use them.

use super::*;
use crate::island::RAMSFOLD;
use crate::world::Look;
use glam::{Vec3, Vec3Swizzles};

pub(super) fn things(world: &World) -> Vec<Item> {
    let post = world.obstacles.iter().filter(|o| o.look == Look::Charger).min_by(|a, b| a.centre.xz().distance(RAMSFOLD).total_cmp(&b.centre.xz().distance(RAMSFOLD)));
    let (at, yaw) = post.map_or((RAMSFOLD, 0.0), |post| (post.centre.xz() + post.dir_to_world(Vec3::new(0.7, 0.0, 0.1)).xz(), post.yaw));
    vec![on(world, ItemKind::DiffLocks, at.x, at.y, 0.5 - yaw).tagged("kit-locks")]
}
