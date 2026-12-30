// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Wood for the houses (`woodpiles.rs`): some on the trailer (`trailer.rs`), most
//! of it along the tide line, and the rest still to come in.

use super::*;
use glam::{Quat, Vec3};
use crate::cargo::rack_centre;
use crate::flotsam::{ADRIFT, strand};
use crate::island::TRAILER;
use crate::trailer::Trailer;

/// Every length of it there is. What has been burnt comes in again on a tide.
const TAGS: [&str; 48] = [
    "drift-a", "drift-b", "drift-c", "drift-d", "drift-e", "drift-f", "drift-g", "drift-h", "drift-i", "drift-j", "drift-k", "drift-l", "drift-m", "drift-n",
    "drift-o", "drift-p", "drift-q", "drift-r", "drift-s", "drift-t", "drift-u", "drift-v", "drift-w", "drift-x", "drift-y", "drift-z", "drift-aa", "drift-ab",
    "drift-ac", "drift-ad", "drift-ae", "drift-af", "drift-ag", "drift-ah", "drift-ai", "drift-aj", "drift-ak", "drift-al", "drift-am", "drift-an", "drift-ao", "drift-ap",
    "drift-aq", "drift-ar", "drift-as", "drift-at", "drift-au", "drift-av",
];
/// How many are out at sea.
const AFLOAT: usize = 10;
/// And how many lie ready on the trailer, for whoever would take them round.
const LOADED: usize = 6;

pub(super) fn things(world: &World) -> Vec<Item> {
    let strand = strand(world);
    if strand.is_empty() {
        return Vec::new();
    }
    let trailer = Trailer::parked(world, TRAILER.0, TRAILER.1).body;
    let lies = |k: usize| {
        if k < TAGS.len() - AFLOAT - LOADED {
            strand[k]
        } else if k < TAGS.len() - LOADED {
            (ADRIFT, Quat::IDENTITY)
        } else {
            // Three abreast, and three on top of those.
            let n = k + LOADED - TAGS.len();
            let at = Vec3::new((n % 3) as f32 * 0.135 - 0.135, (n / 3) as f32 * 0.122 + 0.062, 0.0);
            (rack_centre(&trailer) + trailer.rot * at, trailer.rot)
        }
    };
    TAGS.iter()
        .enumerate()
        .map(|(k, tag)| {
            let (at, lie) = lies(k);
            let mut it = Item::at(ItemKind::Driftwood, at, lie).tagged(tag);
            it.carried = at == ADRIFT;
            it
        })
        .collect()
}
