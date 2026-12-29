// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The back axle of a six-wheeled cooler that went off the steep of the
//! Goat Track (`kit.rs`). It lies where it stopped, in sight of the ruts and
//! about as far from a charging post as anybody would want to carry it.

use super::*;

pub(super) fn things(world: &World) -> Vec<Item> {
    vec![on(world, ItemKind::Axle, 2724.0, 1976.0, 0.7).tagged("kit-axle")]
}
