// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A fish box on two runners with a rope on its nose: the depot's sled.
//! It is a loose thing like the rest, only one that slides, has boards
//! round its deck, and can be towed (`tow.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "SLED",
    half: Vec3::new(0.21, 0.05, 0.36),
    kg: 3.8,
    called: "the sled",
    title: "Box sled",
    sort: "fish box on wooden runners, rope and ring",
};
