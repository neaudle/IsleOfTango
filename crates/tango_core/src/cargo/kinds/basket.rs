// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A willow basket with a hoop over it. It weighs more with berries in (`berries.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "BASKET",
    half: Vec3::new(0.15, 0.095, 0.15),
    kg: crate::berries::EMPTY,
};
