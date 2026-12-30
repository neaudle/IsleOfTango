// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Wood for the evening fire (`hearth.rs`) and the houses (`woodpiles.rs`): a
//! few lengths by the fire already, most of it along the tide line, and the
//! rest still to come in.

use super::*;
use glam::Quat;
use crate::hearth::{ADRIFT, Site};

/// Every length of it there is. What has been burnt comes in again on a tide.
const TAGS: [&str; 42] = [
    "drift-a", "drift-b", "drift-c", "drift-d", "drift-e", "drift-f", "drift-g", "drift-h", "drift-i", "drift-j", "drift-k", "drift-l", "drift-m", "drift-n",
    "drift-o", "drift-p", "drift-q", "drift-r", "drift-s", "drift-t", "drift-u", "drift-v", "drift-w", "drift-x", "drift-y", "drift-z", "drift-aa", "drift-ab",
    "drift-ac", "drift-ad", "drift-ae", "drift-af", "drift-ag", "drift-ah", "drift-ai", "drift-aj", "drift-ak", "drift-al", "drift-am", "drift-an", "drift-ao", "drift-ap",
];
/// How many are stacked by the fire to begin with.
const STACKED: usize = 2;
/// And how many are out at sea.
const AFLOAT: usize = 8;

pub(super) fn things(world: &World) -> Vec<Item> {
    let Some(site) = Site::of(world) else { return Vec::new() };
    let lies = |k: usize| {
        if k < STACKED {
            (site.stack[k].at, site.stack[k].lie)
        } else if k < TAGS.len() - AFLOAT {
            site.strand[k - STACKED]
        } else {
            (ADRIFT, Quat::IDENTITY)
        }
    };
    TAGS.iter()
        .enumerate()
        .map(|(k, tag)| {
            let (at, lie) = lies(k);
            let mut it = Item::at(ItemKind::Driftwood, at, lie).tagged(tag);
            it.carried = at == ADRIFT;
            // One that is lost in the sea comes in on the beach.
            it.home = site.strand[k % site.strand.len()];
            it
        })
        .collect()
}
