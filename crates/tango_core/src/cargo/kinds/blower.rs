// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A long drum fan in a tin shroud that blows over the rover's drive. See `kit.rs`.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "BLOWER",
    // As tall as the rack's rails, so a long load rides over it.
    half: Vec3::new(0.15, 0.03, 0.05),
    kg: 1.2,
    called: "the drive blower",
    title: "Drive blower",
    sort: "a salvaged drum fan in a tin shroud",
};
