// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Wood for the evening fire (`hearth.rs`): a few lengths by it already, and
//! the rest along the tide line.

use super::*;
use crate::hearth::Site;

/// Every length of it there is. What has been burnt comes in again on a tide.
const TAGS: [&str; 14] = ["drift-a", "drift-b", "drift-c", "drift-d", "drift-e", "drift-f", "drift-g", "drift-h", "drift-i", "drift-j", "drift-k", "drift-l", "drift-m", "drift-n"];
/// How many are stacked by the fire to begin with.
const STACKED: usize = 2;

pub(super) fn things(world: &World) -> Vec<Item> {
    let Some(site) = Site::of(world) else { return Vec::new() };
    let lies = |k: usize| if k < STACKED { (site.stack[k].at, site.stack[k].lie) } else { site.strand[(k - STACKED) % site.strand.len()] };
    TAGS.iter()
        .enumerate()
        .map(|(k, tag)| {
            let (at, lie) = lies(k);
            let mut it = Item::at(ItemKind::Driftwood, at, lie).tagged(tag);
            // One that is lost in the sea comes in on the beach.
            it.home = site.strand[k % site.strand.len()];
            it
        })
        .collect()
}
