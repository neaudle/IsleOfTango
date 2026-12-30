// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the runabout has along its flanks to start with (`rover/parts.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "STEP BOARDS",
    half: Vec3::new(0.09, 0.02, 0.1),
    kg: 0.6,
    called: "the step boards",
    title: "Step boards",
    sort: "oak, and rather scuffed",
};
