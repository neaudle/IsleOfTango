// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A bag of beach sand, sewn up tight: a good weight, and it minds nothing it lands on.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "SANDBAG",
    half: Vec3::new(0.13, 0.07, 0.2),
    kg: 4.0,
};
