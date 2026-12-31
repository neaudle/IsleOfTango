// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! An open tin of paint. What is in it goes by the weight, and gets out (`paint.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "TIN OF PAINT",
    half: Vec3::new(0.075, 0.085, 0.075),
    kg: 2.6,
};
