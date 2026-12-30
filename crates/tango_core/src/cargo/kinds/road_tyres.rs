// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The tyres the runabout comes on, four on a strap (`rover/parts.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "ROAD TYRES",
    half: Vec3::new(0.125, 0.125, 0.2),
    kg: 3.0,
    called: "the road tyres",
    title: "Road tyres",
    sort: "four on a strap",
};
