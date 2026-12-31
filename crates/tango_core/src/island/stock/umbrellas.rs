// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's umbrella (`canopy.rs`).

use super::*;

pub(super) fn things(world: &World) -> Vec<Item> {
    vec![crate::canopy::lying(world)]
}
