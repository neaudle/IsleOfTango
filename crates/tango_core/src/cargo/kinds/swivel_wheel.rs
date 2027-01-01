// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A road wheel with its own steering knuckle, lying on its side (`rover/parts.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "SWIVEL WHEEL",
    half: Vec3::new(0.14, 0.065, 0.14),
    kg: 1.25,
};
