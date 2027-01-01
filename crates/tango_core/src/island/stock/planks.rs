// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Loose boards, for the bridge (`works.rs`), a wall or a boat. Five are
//! lying by the depot yard. The rest are wherever timber fetches up: by the jetty, on the sands, and beside the yard on the Shoulder. Nine more
//! are off the bridge at the Gut and along the road to it, enough to mend it.

use super::*;
use glam::Vec2;

/// Side by side on the ground: the first, which way they lie, and their tags.
const LYING: [(Vec2, f32, &[&str]); 9] = [
    (Vec2::new(2603.6, 2371.4), 0.3, &["board-a", "board-b", "board-c", "board-d", "board-e"]),
    (Vec2::new(2637.1, 2527.0), 0.1, &["board-f", "board-g", "board-h"]),
    (Vec2::new(2907.0, 2556.4), -0.25, &["board-i", "board-j", "board-k"]),
    (Vec2::new(2941.4, 2271.5), 0.2, &["board-l", "board-m", "board-n"]),
    (Vec2::new(3097.6, 2934.0), 0.15, &["board-o", "board-p", "board-q"]),
    (Vec2::new(3082.0, 2862.0), -0.3, &["board-r", "board-s", "board-t"]),
    (Vec2::new(3009.5, 2661.0), 0.5, &["board-u", "board-v", "board-w"]),
    // Offcuts left beside the table on the green. One will mend the punt.
    (Vec2::new(2919.6, 3675.0), 0.15, &["green-board", "green-spare"]),
    // One for Eskil's boat, which wants three (`boats.rs`).
    (Vec2::new(2656.6, 2521.0), 0.9, &["board-x"]),
];

pub(super) fn things(world: &World) -> Vec<Item> {
    let mut all = Vec::new();
    for (first, yaw, tags) in LYING {
        let across = Vec2::from_angle(yaw) * 0.46;
        for (k, tag) in tags.iter().enumerate() {
            let at = first + across * k as f32;
            all.push(on(world, ItemKind::Plank, at.x, at.y, yaw + 0.07 * k as f32).tagged(tag));
        }
    }
    for berth in &crate::island::slip::BERTHS {
        all.extend(berth.boards.iter().map(|tag| on(world, ItemKind::Plank, berth.pad.x, berth.pad.y, 0.0).tagged(tag)));
    }
    // And those that are part of a house until something has them off.
    all.extend(crate::siding::spares());
    all
}
