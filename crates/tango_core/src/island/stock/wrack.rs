// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the sea brings in (`drift.rs`). All of it starts out in the water.

use super::*;
use crate::drift::{AWAY, PIECES, Yard};

pub(super) fn things(world: &World) -> Vec<Item> {
    if Yard::find(world).is_none() {
        return Vec::new();
    }
    let sunk = |p: &crate::drift::Piece| {
        let mut it = Item::at(p.kind, AWAY, glam::Quat::IDENTITY);
        it.carried = true;
        it.tagged(p.tag)
    };
    PIECES.iter().map(sunk).collect()
}
