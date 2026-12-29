// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's motor and the differential it turns. See `kit.rs`.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "DRIVE",
    half: Vec3::new(0.09, 0.055, 0.15),
    kg: 3.6,
    called: "the drive",
    title: "Drive",
    sort: "a motor in a finned case, with a shaft to the differential it turns",
};
