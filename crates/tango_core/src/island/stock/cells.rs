// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Every cell there is: some in the lamps about the depot, and the rest where
//! the old carriers stopped (`island/hulks.rs`).

use super::*;
use crate::island::START;

const TAGS: [&str; 8] = ["lamp-cell-a", "lamp-cell-b", "lamp-cell-c", "lamp-cell-d", "lamp-cell-e", "lamp-cell-f", "lamp-cell-g", "lamp-cell-h"];
/// How far from the depot the lamps still have theirs, m.
const KEPT_UP: f32 = 95.0;

pub(super) fn things(world: &World) -> Vec<Item> {
    let lamps = crate::lamps::all(world).filter(|w| w.centre.distance(START) < KEPT_UP);
    let burning = lamps.zip(TAGS).map(|(lamp, tag)| {
        let mut it = Item::at(ItemKind::Cell, lamp.places[0].at, lamp.places[0].lie).tagged(tag);
        it.carried = true;
        it
    });
    burning.chain(crate::island::hulks::cells(world)).collect()
}
