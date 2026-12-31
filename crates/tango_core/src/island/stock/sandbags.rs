// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What whoever was last at the Fling was throwing with it (`island/fling.rs`): one still on the
//! platform, and the rest by the lever.

use super::*;
use crate::island::fling::MIDDLE;
use glam::Vec2;

const LEFT: [(&str, Vec2, f32); 3] = [
    ("sandbag-a", Vec2::new(0.05, 0.1), 0.4),
    ("sandbag-b", Vec2::new(3.0, -2.3), 1.2),
    ("sandbag-c", Vec2::new(2.5, -2.8), 0.2),
];

pub(super) fn things(world: &World) -> Vec<Item> {
    LEFT.map(|(tag, off, yaw)| on(world, ItemKind::Sandbag, MIDDLE.x + off.x, MIDDLE.y + off.y, yaw).tagged(tag)).into()
}
