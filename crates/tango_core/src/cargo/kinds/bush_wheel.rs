// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! One wheel on a fat soft tyre with paddles, lying on its side (`rover/parts.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "BUSH WHEEL",
    half: Vec3::new(0.165, 0.079, 0.165),
    kg: 1.05,
};
