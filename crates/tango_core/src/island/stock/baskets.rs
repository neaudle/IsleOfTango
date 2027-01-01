// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Baskets for berries, each hung up in some house until it is wanted (`berries.rs`).

use super::*;
use crate::berries::STOWED;
use glam::Quat;

const TAGS: [&str; 9] = ["basket-a", "basket-b", "basket-c", "basket-d", "basket-e", "basket-f", "basket-g", "basket-h", "basket-i"];

pub(super) fn things(world: &World) -> Vec<Item> {
    if world.places.is_empty() {
        return Vec::new();
    }
    let hangs = |tag: &&'static str| {
        let mut it = Item::at(ItemKind::Basket, STOWED, Quat::IDENTITY).tagged(tag);
        it.carried = true;
        it
    };
    TAGS.iter().map(hangs).collect()
}
