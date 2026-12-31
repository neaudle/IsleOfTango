// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A sawn timber, as long as a grown-up is tall and more than two of them can sit on.
//! Chompy can lift one, and the rover knows all about it.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "TIMBER",
    half: Vec3::new(0.14, 0.03, 0.9),
    kg: 4.5,
};
