// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A hammer, stood on its head: the handle runs up. See `game/hammer.rs`.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "HAMMER",
    half: Vec3::new(0.02, 0.16, 0.05),
    kg: 0.9,
    called: "the hammer",
    title: "Hammer",
    sort: "an ash handle and a square iron head",
};
