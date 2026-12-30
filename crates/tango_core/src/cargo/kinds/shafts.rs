// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A front differential with its two half-shafts (`kit.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "SHAFTS",
    half: Vec3::new(0.21, 0.045, 0.05),
    kg: 2.4,
    called: "the front shafts",
    title: "Front shafts",
    sort: "a differential and two half-shafts",
};
