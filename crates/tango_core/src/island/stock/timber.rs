// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Timber for mending, two bundles to a stack: against the depot's yard
//! wall, and in the wool shed yard across the water.

use super::*;

pub(super) fn things(world: &World) -> Vec<Item> {
    vec![
        on(world, ItemKind::Boards, 2588.75, 2368.2, 0.13).tagged("depot-boards-a"),
        on(world, ItemKind::Boards, 2589.05, 2368.3, 0.13).tagged("depot-boards-b"),
        on(world, ItemKind::Boards, 5431.0, 2412.0, 0.3).tagged("ramsfold-boards-a"),
        on(world, ItemKind::Boards, 5431.3, 2412.1, 0.3).tagged("ramsfold-boards-b"),
    ]
}
