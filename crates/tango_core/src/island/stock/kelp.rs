// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Kelp along the tide line, for the cabbage patch (`garden.rs`).

use super::*;
use crate::garden::Site;

/// Every hank of it there is. What has been dug in comes in again on a tide.
const TAGS: [&str; 12] = ["kelp-a", "kelp-b", "kelp-c", "kelp-d", "kelp-e", "kelp-f", "kelp-g", "kelp-h", "kelp-i", "kelp-j", "kelp-k", "kelp-l"];

pub(super) fn things(world: &World) -> Vec<Item> {
    let Some(site) = Site::of(world) else { return Vec::new() };
    TAGS.iter().zip(&site.strand).map(|(tag, &(at, lie))| Item::at(ItemKind::Kelp, at, lie).tagged(tag)).collect()
}
