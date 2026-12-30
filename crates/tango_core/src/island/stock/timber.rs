// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Timber for mending: two bundles against the depot's yard wall.

use super::*;

pub(super) fn things(world: &World) -> Vec<Item> {
    vec![
        on(world, ItemKind::Boards, 2588.6, 2370.6, 0.13).tagged("depot-boards-a"),
        on(world, ItemKind::Boards, 2588.9, 2370.7, 0.13).tagged("depot-boards-b"),
    ]
}
