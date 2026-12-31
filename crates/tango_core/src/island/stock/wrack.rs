// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What is still out at sea, until a gale brings it in (`wrack.rs`).

use super::*;

pub(super) fn things(_: &World) -> Vec<Item> {
    crate::wrack::at_sea().collect()
}
