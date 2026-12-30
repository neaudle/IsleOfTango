// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Timber for the bridges there could be (`works`).

use super::*;

pub(super) fn things(world: &World) -> Vec<Item> {
    let sites = crate::works::SITES.iter().filter(|s| world.spans.iter().any(|p| p.name == s.name));
    sites.flat_map(|s| &s.loads).map(|l| on(world, ItemKind::Baulk, l.at.x, l.at.y, l.yaw).tagged(l.tag)).collect()
}
