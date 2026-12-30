// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Bundles of firewood for whoever is short of it (`hearth.rs`), by the
//! timber stack in the depot's yard.

use super::*;
use glam::Vec2;

pub(super) fn things(world: &World) -> Vec<Item> {
    let bundle = |k: usize| {
        let at = Vec2::new(2587.3 + 0.12 * k as f32, 2371.6 + 0.6 * k as f32);
        on(world, ItemKind::Firewood, at.x, at.y, 0.13)
    };
    crate::hearth::BUNDLES.into_iter().enumerate().map(|(k, tag)| bundle(k).tagged(tag)).collect()
}
