// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The footballs, one to a green, each on the middle of its pitch.

use super::*;

pub(super) fn things(world: &World) -> Vec<Item> {
    super::super::pitches(world).into_iter().map(|p| on(world, ItemKind::Ball, p.centre.x, p.centre.y, 0.0).tagged(p.ball)).collect()
}
