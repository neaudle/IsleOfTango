// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Bundles of firewood for whoever is short of it (`hearth.rs`), by the
//! timber stack in the depot's yard and outside the mill they come from.

use super::*;
use glam::Vec2;

pub(super) fn things(world: &World) -> Vec<Item> {
    let bundle = |k: usize| {
        let (at, yaw) = match k {
            0 | 1 => (Vec2::new(2587.3 + 0.12 * k as f32, 2371.6 + 0.6 * k as f32), 0.13),
            _ => (crate::island::stavewick::yard(-5.6, 2.6 - 0.6 * k as f32), 0.29),
        };
        on(world, ItemKind::Firewood, at.x, at.y, yaw)
    };
    crate::hearth::BUNDLES.into_iter().enumerate().map(|(k, tag)| bundle(k).tagged(tag)).collect()
}
