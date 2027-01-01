// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Sawn timbers, for whatever somebody is making (`makings.rs`). Marit has got one of them as
//! far as the Quay by herself. The rest are where they were tipped off a cart, up on the
//! Shoulder, and where the sea left them, on the sands. There are two more than she needs.

use super::*;
use glam::Vec2;

/// Side by side on the ground: the first, which way they lie, and their tags.
const LYING: [(Vec2, f32, &[&str]); 4] = [
    (Vec2::new(2546.0, 2500.6), 1.2, &["timber-a"]),
    (Vec2::new(2946.6, 2266.0), 0.35, &["timber-b", "timber-c", "timber-d"]),
    (Vec2::new(2912.0, 2553.0), -0.5, &["timber-e", "timber-f", "timber-g"]),
    // Unloaded on the shore below Hagg End.
    (Vec2::new(2884.0, 3593.0), -0.18, &["creel-timber", "creel-spare"]),
];

pub(super) fn things(world: &World) -> Vec<Item> {
    let mut all = Vec::new();
    for (first, yaw, tags) in LYING {
        let across = Vec2::from_angle(yaw) * 0.4;
        for (k, tag) in tags.iter().enumerate() {
            let at = first + across * k as f32;
            all.push(on(world, ItemKind::Timber, at.x, at.y, yaw + 0.06 * k as f32).tagged(tag));
        }
    }
    for plan in &crate::island::plans::PLANS {
        all.extend(plan.started.iter().map(|tag| on(world, plan.wants, plan.at.x, plan.at.y, 0.0).tagged(tag)));
    }
    all
}
