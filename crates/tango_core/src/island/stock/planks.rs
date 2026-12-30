// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Boards for the roof over the evening fire (`works.rs`). Three are up, and
//! two are lying near it for Maro. The rest are wherever timber fetches up:
//! by the jetty, on the sands, and beside the yard on the Shoulder.

use super::*;
use glam::Vec2;

const UP: [&str; 3] = ["board-a", "board-b", "board-c"];
/// Side by side on the ground: the first, which way they lie, and their tags.
const LYING: [(Vec2, f32, &[&str]); 4] = [
    (Vec2::new(2603.6, 2371.4), 0.3, &["board-d", "board-e"]),
    (Vec2::new(2637.1, 2527.0), 0.1, &["board-f", "board-g", "board-h"]),
    (Vec2::new(2907.0, 2556.4), -0.25, &["board-i", "board-j", "board-k"]),
    (Vec2::new(2941.4, 2271.5), 0.2, &["board-l", "board-m", "board-n"]),
];

pub(super) fn things(world: &World) -> Vec<Item> {
    let mut all = Vec::new();
    for work in crate::works::all(world) {
        for (tag, put) in UP.iter().zip(&work.places) {
            let mut it = Item::at(ItemKind::Plank, put.at, put.lie).tagged(tag);
            it.carried = true;
            all.push(it);
        }
    }
    for (first, yaw, tags) in LYING {
        let across = Vec2::from_angle(yaw) * 0.46;
        for (k, tag) in tags.iter().enumerate() {
            let at = first + across * k as f32;
            all.push(on(world, ItemKind::Plank, at.x, at.y, yaw + 0.07 * k as f32).tagged(tag));
        }
    }
    all
}
