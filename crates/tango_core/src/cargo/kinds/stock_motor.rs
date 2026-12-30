// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The runabout's own little motor (`rover/parts.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "STOCK MOTOR",
    half: Vec3::new(0.075, 0.07, 0.1),
    kg: 2.4,
    called: "the little motor",
    title: "Little motor",
    sort: "good for a village",
};
