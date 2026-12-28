// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The jetty charger's battery, waiting in the depot yard for a lift.

use super::*;

pub(super) fn things(world: &World) -> Vec<Item> {
    vec![on(world, ItemKind::Battery, 2596.4, 2373.9, 0.4).tagged("jetty-battery")]
}
