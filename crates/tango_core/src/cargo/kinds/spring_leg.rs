// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A leg with a big spring in it to bolt on the rover (`rover/legs.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "SPRING LEG",
    half: Vec3::new(0.06, 0.06, 0.2),
    kg: 2.0,
};
