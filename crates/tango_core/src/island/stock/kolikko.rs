// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;
use crate::island::{START, START_HEADING};
use glam::Vec2;

pub(super) fn things(world: &World) -> Vec<Item> {
    let forward = Vec2::new(START_HEADING.sin(), -START_HEADING.cos());
    [("kolikko-a", 0.95, 0.54), ("kolikko-b", 3.4, -0.65), ("kolikko-c", 6.5, 0.85)]
        .into_iter().map(|(tag, ahead, side)| {
            let p = START + forward * ahead + forward.perp() * side;
            on(world, ItemKind::Kolikko, p.x, p.y, START_HEADING).tagged(tag)
        }).collect()
}
