// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A second battery for the rover. See `power.rs` and `kit.rs`.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "PACK",
    half: Vec3::new(0.05, 0.04, 0.09),
    kg: 2.8,
    called: "the second pack",
    title: "Second pack",
    sort: "an old storage pack with a new strap",
};
