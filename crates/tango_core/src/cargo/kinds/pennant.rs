// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A pennant for the rover's aerial, rolled on its clip. See `kit.rs`.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "PENNANT",
    half: Vec3::new(0.035, 0.03, 0.07),
    kg: 0.3,
    called: "the pennant",
    title: "Pennant",
    sort: "cloth rolled on a spring clip",
};
