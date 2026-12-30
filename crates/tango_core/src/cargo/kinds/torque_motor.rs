// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A bigger motor off a net hauler: all pull, and in no hurry (`rover/parts.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "TORQUE MOTOR",
    half: Vec3::new(0.085, 0.08, 0.12),
    kg: 3.4,
};
