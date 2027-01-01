// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! One wheel on the tyre the runabout comes on, lying on its side (`rover/parts.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "ROAD WHEEL",
    half: Vec3::new(0.10, 0.035, 0.10),
    kg: 0.45,
};
