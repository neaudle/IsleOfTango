// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Peat at Hagg End (`peat.rs`): some of it cut and stood out to dry, and the
//! rest still under the moss.

use super::*;
use crate::flotsam::ADRIFT;
use crate::peat::{OUT, stood, weighs};
use glam::Quat;

const TAGS: [&str; 18] = [
    "peat-a", "peat-b", "peat-c", "peat-d", "peat-e", "peat-f", "peat-g", "peat-h", "peat-i", "peat-j", "peat-k", "peat-l", "peat-m", "peat-n", "peat-o", "peat-p", "peat-q", "peat-r",
];

pub(super) fn things(world: &World) -> Vec<Item> {
    if world.places.is_empty() {
        return Vec::new();
    }
    let load = |(k, tag): (usize, &&'static str)| {
        if k >= OUT {
            let mut it = Item::at(ItemKind::Peat, ADRIFT, Quat::IDENTITY).tagged(tag);
            it.carried = true;
            return it;
        }
        // The first of them have been out for days, and the last since this morning.
        let mut it = stood(world, k).tagged(tag);
        it.mass = weighs((k as f32 / OUT as f32 - 0.35).max(0.0) * 1.4);
        it
    };
    TAGS.iter().enumerate().map(load).collect()
}
