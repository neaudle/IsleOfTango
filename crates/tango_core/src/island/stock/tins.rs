// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Renn's dinner, on the sorting crate until the depot's cooler takes it
//! up, and yesterday's tin waiting by the relay to come down.

use super::*;

pub(super) fn things(world: &World) -> Vec<Item> {
    vec![shelved(world, false, 0).tagged(TINS[0]), shelved(world, true, 1).tagged(TINS[1])]
}

fn shelved(world: &World, mast: bool, slot: usize) -> Item {
    let mut tin = Item::at(ItemKind::Tin, tin_shelf(world, mast, slot).0, glam::Quat::IDENTITY);
    tin.carried = true;
    tin
}
