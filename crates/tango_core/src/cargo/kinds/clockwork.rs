// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A little motor with a very big spring (`rover/clockwork.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "WIND-UP MOTOR",
    half: Vec3::new(0.1, 0.1, 0.12),
    kg: 4.5,
};
