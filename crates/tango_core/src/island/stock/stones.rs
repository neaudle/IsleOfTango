// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The loose stones on the banks above the hill roads, and the ones the
//! last rain already brought down (`scree`).

use super::*;

pub(super) fn things(world: &World) -> Vec<Item> {
    crate::scree::lies(world)
        .into_iter()
        .map(|lie| {
            let at = if lie.down { lie.fall } else { lie.perch };
            // They have lain there since before anybody looked: bedded in,
            // and still until something touches them.
            let mut stone = Item::on_ground(lie.kind, world, at.x, at.y, lie.yaw).tagged(lie.tag);
            stone.asleep = true;
            stone
        })
        .collect()
}
