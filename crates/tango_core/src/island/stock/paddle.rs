// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A paddle with no boat, left up the beach by the jetty.

use super::*;

pub(super) fn things(world: &World) -> Vec<Item> {
    vec![on(world, ItemKind::Paddle, 2598.0, 2526.0, 0.6).tagged("beach-paddle")]
}
