// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Every cabbage there is: the first few in the ground, where the garden sets
//! them at whatever size they have got to, and the rest
//! still seed.

use super::*;
use crate::garden::{NOWHERE, PLANTS, Site};

const TAGS: [&str; 12] = ["cabbage-a", "cabbage-b", "cabbage-c", "cabbage-d", "cabbage-e", "cabbage-f", "cabbage-g", "cabbage-h", "cabbage-i", "cabbage-j", "cabbage-k", "cabbage-l"];

pub(super) fn things(world: &World) -> Vec<Item> {
    let Some(site) = Site::of(world) else { return Vec::new() };
    let up = glam::Vec3::Y * ItemKind::Cabbage.build().0.y;
    let places = site.places.iter().chain(std::iter::repeat(&NOWHERE));
    TAGS.iter()
        .zip(places)
        .enumerate()
        .map(|(k, (tag, &top))| {
            // No two of them sit the same way up.
            let lie = glam::Quat::from_euler(glam::EulerRot::YXZ, k as f32 * 1.9, 0.2, 0.1);
            let mut it = Item::at(ItemKind::Cabbage, top + up, lie).tagged(tag);
            it.carried = true;
            // One fished out of the sea is left where somebody will see it.
            it.home = (site.found(world, k), lie);
            it
        })
        .collect()
}

const _: () = assert!(TAGS.len() == PLANTS + 4);
