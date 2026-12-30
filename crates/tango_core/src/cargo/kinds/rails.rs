// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A longer pair of rails for the rover (`kit.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "RAILS",
    half: Vec3::new(0.07, 0.035, 0.42),
    kg: 3.3,
    called: "a pair of rails",
    title: "Rover rails",
    sort: "drilled steel channel",
};
