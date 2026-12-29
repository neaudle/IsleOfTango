// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The depot's wagon, standing in the yard on the cooler's left hand where
//! it starts, nose the same way: pull out ahead of it and back up to its bar.
//! The right hand is the way round to the charger, and stays clear.

use super::*;

pub(super) fn things(world: &World) -> Vec<Item> {
    vec![crate::wagon::standing(world, glam::Vec2::new(2598.14, 2371.3), 2.6).tagged("depot-wagon")]
}
