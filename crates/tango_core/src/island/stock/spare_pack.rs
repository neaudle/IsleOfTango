// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The pack that used to run the Saltgrass Jetty charger (`power.rs`). It
//! stands on the road side of the post, clear of its shadow and of the cradle,
//! so whoever brings the new one down from the depot finds it there.

use super::*;

pub(super) fn things(world: &World) -> Vec<Item> {
    let c = crate::island::JETTY_CRADLE;
    vec![on(world, ItemKind::SparePack, c.x + 0.6, c.y - 1.0, 0.35).tagged("kit-pack")]
}
