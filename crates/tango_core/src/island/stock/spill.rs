// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Whose duck it is nobody knows. It is in the hot spring, near enough to the
//! side for Chompy to reach.

use super::*;
use crate::island::spill::WARM;

pub(super) fn things(world: &World) -> Vec<Item> {
    let at = WARM + glam::Vec2::new(-0.6, 0.2);
    let mut duck = on(world, ItemKind::Duck, at.x, at.y, 2.4).tagged("duck");
    // Afloat, with its feet under.
    duck.pos.y = world.water_level(at.x, at.y) + duck.half.y * 0.6;
    duck.home.0 = duck.pos;
    vec![duck]
}
