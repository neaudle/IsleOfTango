// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The fish (`fishing.rs`). All of them are in the sea to begin with. This is
//! how many can be out of it at once, and one that is eaten is another to catch.

use super::*;
use crate::flotsam::ADRIFT;
use glam::Quat;

const TAGS: [&str; 24] = [
    "fish-a", "fish-b", "fish-c", "fish-d", "fish-e", "fish-f", "fish-g", "fish-h", "fish-i", "fish-j", "fish-k", "fish-l",
    "fish-m", "fish-n", "fish-o", "fish-p", "fish-q", "fish-r", "fish-s", "fish-t", "fish-u", "fish-v", "fish-w", "fish-x",
];

pub(super) fn things(world: &World) -> Vec<Item> {
    if world.places.is_empty() {
        return Vec::new();
    }
    let swims = |tag: &&'static str| {
        let mut it = Item::at(ItemKind::Fish, ADRIFT, Quat::IDENTITY).tagged(tag);
        it.carried = true;
        it
    };
    TAGS.iter().map(swims).collect()
}
