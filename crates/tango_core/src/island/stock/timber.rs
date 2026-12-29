// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Timber for mending, two bundles to a stack: against the depot's yard
//! wall, in the wool shed yard across the water and by the mill they came from.

use super::*;

pub(super) fn things(world: &World) -> Vec<Item> {
    let by_mill = |along: f32, tag| {
        let at = super::super::stavewick::yard(-6.3 + along, 7.0);
        on(world, ItemKind::Boards, at.x, at.y, 0.29).tagged(tag)
    };
    vec![
        on(world, ItemKind::Boards, 2588.6, 2370.6, 0.13).tagged("depot-boards-a"),
        on(world, ItemKind::Boards, 2588.9, 2370.7, 0.13).tagged("depot-boards-b"),
        on(world, ItemKind::Boards, 5431.0, 2412.0, 0.3).tagged("ramsfold-boards-a"),
        on(world, ItemKind::Boards, 5431.3, 2412.1, 0.3).tagged("ramsfold-boards-b"),
        by_mill(0.0, "stavewick-boards-a"),
        by_mill(0.35, "stavewick-boards-b"),
    ]
}
