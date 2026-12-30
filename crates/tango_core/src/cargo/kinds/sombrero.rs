// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A straw sombrero, a long way from anywhere it makes sense (`rover/parts.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "SOMBRERO",
    half: Vec3::new(0.115, 0.045, 0.115),
    kg: 0.3,
    called: "the sombrero",
    title: "Sombrero",
    sort: "straw, and nobody will explain it",
};
