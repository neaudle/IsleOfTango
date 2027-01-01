// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Biscuit, who has gone to have a look at something (`flock.rs`).

use super::*;
use crate::flock::{LAMB, STRAYS};

pub(super) fn things(world: &World) -> Vec<Item> {
    if world.place_named(crate::island::woolgather::WOOLGATHER).is_none() {
        return Vec::new();
    }
    vec![on(world, ItemKind::Lamb, STRAYS[0].x, STRAYS[0].y, 2.4).tagged(LAMB)]
}
