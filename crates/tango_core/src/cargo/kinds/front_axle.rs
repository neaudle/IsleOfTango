// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's front axle, off the frame. See `kit.rs`.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "FRONT AXLE",
    half: Vec3::new(0.17, 0.11, 0.11),
    kg: 2.8,
    called: "the front axle",
    title: "Front axle",
    sort: "two sprung wheels on a beam, with a rod across to steer them",
};
