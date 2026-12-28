// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A bundle of sawn boards tied with twine, for mending a wall.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "BOARDS",
    half: Vec3::new(0.08, 0.04, 0.29),
    kg: 3.4,
    called: "a bundle of boards",
    title: "Bundle of boards",
    sort: "sawn boards tied with twine",
};
