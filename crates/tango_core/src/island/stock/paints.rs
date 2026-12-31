// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tins of paint left standing about by whoever was using them (`paint.rs`).

use super::*;
use crate::paint::POTS;

pub(super) fn things(world: &World) -> Vec<Item> {
    if world.places.is_empty() {
        return Vec::new();
    }
    POTS.iter().map(|p| on(world, ItemKind::PaintPot, p.at.x, p.at.y, p.at.x).tagged(p.tag)).collect()
}
