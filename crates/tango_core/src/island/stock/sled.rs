// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The depot's sled, lying in the yard on the cooler's right hand where it
//! starts, nose the same way: pull out ahead of it and back up to its ring.

use super::*;

pub(super) fn things(world: &World) -> Vec<Item> {
    vec![on(world, ItemKind::Sled, 2594.44, 2373.29, 2.6).tagged("depot-sled")]
}
