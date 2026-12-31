// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The bed of the rover: boards with a rail round them (`rover/parts.rs`).
//! Without it whatever is on the rover slides off.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "FLATBED",
    half: Vec3::new(0.2, 0.045, 0.295),
    kg: 3.6,
};
