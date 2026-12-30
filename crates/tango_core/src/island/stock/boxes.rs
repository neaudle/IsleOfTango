// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Two empty boxes in the depot yard, by the sorting crate.

use super::*;

pub(super) fn things(world: &World) -> Vec<Item> {
    vec![on(world, ItemKind::Parcel, 2590.9, 2375.4, 1.2).tagged("yard-box-a"), on(world, ItemKind::Parcel, 2592.6, 2374.4, 2.6).tagged("yard-box-b")]
}
