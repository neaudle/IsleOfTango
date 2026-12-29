// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The belts off the snow tractor that kept the old line over Gannet Neck
//! (`belts.rs`). They lie beside the Neck Track, which is a struggle
//! on front wheels alone, on the way to the black sand of the ocean shore.

use super::*;

pub(super) fn things(world: &World) -> Vec<Item> {
    let at = crate::island::TRACKS_AT;
    vec![on(world, ItemKind::Tracks, at.x, at.y, 0.5).tagged("kit-tracks")]
}
