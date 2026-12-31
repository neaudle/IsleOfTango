// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A float to bolt on the rover, along a flank or across the tail (`rover/parts.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "FLOAT",
    half: Vec3::new(0.065, 0.065, 0.34),
    kg: 1.7,
};
