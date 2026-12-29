// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Four long planks, strapped. They stick out behind anything the rover has.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "PLANKS",
    half: Vec3::new(0.1, 0.05, 0.55),
    kg: 8.5,
    called: "the planks",
    title: "Sawn planks",
    sort: "green spruce, strapped in a bundle",
};
