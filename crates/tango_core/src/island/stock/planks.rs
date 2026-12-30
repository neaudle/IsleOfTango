// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Boards for what there is to build (`works.rs`), the roof over the evening
//! fire first. Three are up, and
//! two are lying near it. The rest are wherever timber fetches up:
//! by the jetty, on the sands, and beside the yard on the Shoulder. Nine more
//! are off the bridge at the Gut and along the road to it, enough to mend it.

use super::*;
use glam::Vec2;

const UP: [&str; 3] = ["board-a", "board-b", "board-c"];
/// Side by side on the ground: the first, which way they lie, and their tags.
const LYING: [(Vec2, f32, &[&str]); 7] = [
    (Vec2::new(2603.6, 2371.4), 0.3, &["board-d", "board-e"]),
    (Vec2::new(2637.1, 2527.0), 0.1, &["board-f", "board-g", "board-h"]),
    (Vec2::new(2907.0, 2556.4), -0.25, &["board-i", "board-j", "board-k"]),
    (Vec2::new(2941.4, 2271.5), 0.2, &["board-l", "board-m", "board-n"]),
    (Vec2::new(3097.6, 2934.0), 0.15, &["board-o", "board-p", "board-q"]),
    (Vec2::new(3082.0, 2862.0), -0.3, &["board-r", "board-s", "board-t"]),
    (Vec2::new(3009.5, 2661.0), 0.5, &["board-u", "board-v", "board-w"]),
];

pub(super) fn things(world: &World) -> Vec<Item> {
    let mut all = Vec::new();
    for work in crate::works::all(world).iter().filter(|w| w.nailed() && w.wants == ItemKind::Plank) {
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
