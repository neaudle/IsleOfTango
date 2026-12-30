// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A hank of kelp, off the tide line. Cabbages do well on it (`garden.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "KELP",
    half: Vec3::new(0.13, 0.05, 0.19),
    kg: 2.4,
    called: "the kelp",
    title: "Hank of kelp",
    sort: "wet, and good for the ground",
};
