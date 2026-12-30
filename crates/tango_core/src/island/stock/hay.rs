// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Hay: one lot by the road into Ramsfold, a short push from the flock, and
//! the rest left out down the Stair, two of them on the brink of a drop.

use super::*;
use crate::island::stair;

pub(super) fn things(world: &World) -> Vec<Item> {
    if !world.places.iter().any(|p| p.name == stair::SOUTH_HEAD) {
        return Vec::new();
    }
    stair::HAY
        .into_iter()
        .map(|(tag, x, z)| {
            // Settled into the grass until something touches it.
            let mut hay = on(world, ItemKind::Hay, x, z, x).tagged(tag);
            hay.asleep = true;
            hay
        })
        .collect()
}
