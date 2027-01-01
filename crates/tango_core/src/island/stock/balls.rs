// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The footballs, one to a green, one kicked all the way down to the boats.

use super::*;

pub(super) fn things(world: &World) -> Vec<Item> {
    use crate::island::moor;
    super::super::pitches(world).into_iter().map(|p| {
        let at = if p.ball == moor::pitch().ball { moor::BALL } else { p.centre };
        on(world, ItemKind::Ball, at.x, at.y, 0.0).tagged(p.ball)
    }).collect()
}
