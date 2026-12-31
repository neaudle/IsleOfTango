// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A load of peats, roped together: an armful for a grown-up. This is what it
//! weighs when it is dry. Narrow enough for a claw, which opens 0.3 m. Fresh from the bank there is a lot of water in it (`peat.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "PEATS",
    half: Vec3::new(0.115, 0.14, 0.21),
    kg: 4.5,
};
