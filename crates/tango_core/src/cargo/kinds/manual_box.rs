// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Three gears and a lever. See `gearing.rs`.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "MANUAL BOX",
    half: Vec3::new(0.055, 0.04, 0.06),
    kg: 2.2,
    called: "the manual gearbox",
    title: "Manual gearbox",
    sort: "a small three-speed gearbox with a lever and its cable",
};
