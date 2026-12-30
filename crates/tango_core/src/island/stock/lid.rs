// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Lid, in the mouth of the Kettle until somebody gives it a nudge.

use crate::cargo::{Item, ItemKind};
use crate::world::World;
use crate::island::kettle::LID;

pub(super) fn things(world: &World) -> Vec<Item> {
    let seat = glam::Vec3::new(LID.x, world.height(LID.x, LID.y) + ItemKind::Lid.facts().half.y, LID.y);
    vec![Item::at(ItemKind::Lid, seat, glam::Quat::IDENTITY).tagged("kettle-lid")]
}
