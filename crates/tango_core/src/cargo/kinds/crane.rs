// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's own crane, unbolted: the arm folded on its foot. See `kit.rs`.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "CRANE",
    half: Vec3::new(0.07, 0.06, 0.17),
    kg: 3.0,
    called: "the crane",
    title: "Crane",
    sort: "a telescoping arm folded on its foot, claw and all",
};
