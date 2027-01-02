// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A length of rover: two rails with rungs between, a deck mount and a hub each side for
//! a wheel. It links on behind (`rover/parts.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "LADDER FRAME",
    half: Vec3::new(0.21, 0.091, 0.23),
    kg: 1.5,
};
