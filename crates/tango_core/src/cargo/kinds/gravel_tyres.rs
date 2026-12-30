// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tyres for made roads that nobody has paved, four on a strap (`rover/parts.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "GRAVEL TYRES",
    half: Vec3::new(0.125, 0.125, 0.2),
    kg: 3.2,
};
