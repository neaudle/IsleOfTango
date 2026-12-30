// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The paddle of Tove's skiff, lying in it (`skiff.rs`).

use super::*;
use crate::skiff::{PADDLE_TAG, Waters};

pub(super) fn things(world: &World) -> Vec<Item> {
    let Some(waters) = Waters::find(world) else { return Vec::new() };
    let mut paddle = on(world, ItemKind::Paddle, waters.berth.x, waters.berth.y, 0.0).tagged(PADDLE_TAG);
    paddle.carried = true;
    vec![paddle]
}
