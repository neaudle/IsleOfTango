// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Parts for the rover (`rover/parts.rs`) that there are to find (`island::FINDS`).

use super::*;
use crate::island::FINDS;

pub(super) fn things(world: &World) -> Vec<Item> {
    FINDS.iter().map(|f| {
        let at = f.lies();
        on(world, f.kind, at.x, at.y, f.yaw).tagged(f.tag)
    }).collect()
}
