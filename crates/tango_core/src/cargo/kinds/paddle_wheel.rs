// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A paddle drum on rubber runners, lying on its side (`rover/parts.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "PADDLE WHEEL",
    half: Vec3::new(0.16, 0.075, 0.16),
    kg: 1.65,
};
