// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A motor out of something that went a good deal faster (`rover/parts.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "RALLY POWERTRAIN",
    half: Vec3::new(0.12, 0.08, 0.125),
    kg: 5.0,
};
