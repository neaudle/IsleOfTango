// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The cookpot. It is indoors until somebody has supper out (`feast.rs`).

use super::*;
use crate::cargo::ADRIFT;
use glam::Quat;

pub(super) fn things(world: &World) -> Vec<Item> {
    if world.places.is_empty() {
        return Vec::new();
    }
    let mut it = Item::at(ItemKind::Cookpot, ADRIFT, Quat::IDENTITY).tagged(crate::feast::POT);
    it.carried = true;
    vec![it]
}
