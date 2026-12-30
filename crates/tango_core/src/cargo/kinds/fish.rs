// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A fish, lying on its side as they do out of the water. This is a middling
//! one. No two weigh the same: `fishing::sized` says how big one of a weight is.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "FISH",
    half: Vec3::new(0.075, 0.042, 0.34),
    kg: 3.0,
};
