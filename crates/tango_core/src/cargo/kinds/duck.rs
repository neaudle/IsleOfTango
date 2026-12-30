// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A rubber duck that lives in the hot spring (`island/spill.rs`). It floats
//! wherever it is put, and it goes on Chompy's head (`rover/parts.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "DUCK",
    half: Vec3::new(0.06, 0.07, 0.085),
    kg: 0.25,
    called: "the duck",
    title: "Rubber duck",
    sort: "rubber, and very calm about everything",
};
