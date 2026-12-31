// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A pipe with a fire in it to bolt on the rover (`rover/jets.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "PULSEJET",
    half: Vec3::new(0.06, 0.06, 0.4),
    kg: 2.3,
};
