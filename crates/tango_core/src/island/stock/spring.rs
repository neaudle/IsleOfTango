// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The slab stuck in the runnel at the hot spring (`spring`).

use super::*;

pub(super) fn things(world: &World) -> Vec<Item> {
    let Some(spring) = &world.spring else { return Vec::new() };
    // Broadside on across the gap, as the water left it.
    let (at, across) = (spring.plan.gap, spring.down().perp());
    let mut slab = Item::on_ground(ItemKind::Slab, world, at.x, at.y, -across.y.atan2(across.x)).tagged(crate::spring::STONE);
    slab.asleep = true;
    vec![slab]
}
