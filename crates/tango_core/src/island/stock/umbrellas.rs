// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! An umbrella for everybody who keeps one. Each is stood by its owner's
//! door as soon as there is somebody to own it (`people/brolly.rs`).

use super::*;
use crate::people::brolly::OWNERS;

pub(super) fn things(world: &World) -> Vec<Item> {
    // Until then, out of everybody's way and off the edge of the map.
    let umbrella = |&(_, tag): &(&'static str, &'static str)| {
        let mut it = Item::on_ground(ItemKind::Umbrella, world, 60.0, 60.0, 0.0);
        it.pos.y = -40.0;
        it.home.0 = it.pos;
        it.carried = true;
        it.tagged(tag)
    };
    OWNERS.iter().map(umbrella).collect()
}
