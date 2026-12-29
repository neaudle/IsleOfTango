// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the depot has for sale (`game/stores.rs`): parts off the last
//! freighter, side by side at the edge of the yard, where the spanners can
//! reach them from where the cooler starts.

use super::*;

pub(super) fn things(world: &World) -> Vec<Item> {
    vec![
        on(world, ItemKind::HaulMotors, 2592.3, 2376.6, 0.2).tagged("kit-motors"),
        on(world, ItemKind::MeterBox, 2592.9, 2376.8, 0.2).tagged("kit-meters"),
        on(world, ItemKind::RearDrive, 2591.7, 2376.4, 0.2).tagged("kit-rear"),
    ]
}
