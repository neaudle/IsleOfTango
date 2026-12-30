// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A motor for the rover (`kit.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "MOTOR",
    half: Vec3::new(0.07, 0.07, 0.12),
    kg: 5.0,
    called: "a rover motor",
    title: "Rover motor",
    sort: "copper and iron",
};
