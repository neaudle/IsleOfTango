// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Ibuki's fish tote, at the end of the jetty with the rest of his gear.

use super::*;

pub(super) fn things(world: &World) -> Vec<Item> {
    vec![on(world, ItemKind::Tote, 2641.4, 2562.5, 2.0).tagged("jetty-tote")]
}
