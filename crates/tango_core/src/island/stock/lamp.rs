// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What is lying about on the Lamp.

use super::*;
use crate::island::lamp;

pub(super) fn things(world: &World) -> Vec<Item> {
    let at = lamp::beside_the_bench();
    vec![on(world, ItemKind::SouWester, at.x, at.y, 0.7).tagged("sou-wester")]
}
