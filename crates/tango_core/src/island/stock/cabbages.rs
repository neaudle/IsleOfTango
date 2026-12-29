// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A cabbage on the stall for everybody who comes for one.

use super::*;
use crate::people::shopping::SHOPPERS;

pub(super) fn things(world: &World) -> Vec<Item> {
    let cabbage = |&(_, tag, east, slot): &(&'static str, &'static str, bool, usize)| {
        let at = super::super::stall_place(world, east, slot)?;
        // No two of them sit the same way up.
        let mut it = Item::at(ItemKind::Cabbage, at, glam::Quat::from_euler(glam::EulerRot::YXZ, slot as f32 * 1.9, 0.25, 0.1));
        it.carried = true;
        Some(it.tagged(tag))
    };
    SHOPPERS.iter().filter_map(cabbage).collect()
}
