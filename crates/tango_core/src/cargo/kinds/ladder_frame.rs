// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A length of rover: two rails with rungs between, a bed on top and a pair of
//! wheels, pushed in under it until it is linked on behind (`rover/parts.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "LADDER FRAME",
    half: Vec3::new(0.21, 0.185, 0.23),
    kg: 4.0,
};
