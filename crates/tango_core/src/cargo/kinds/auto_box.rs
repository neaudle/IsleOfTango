// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Three gears that change by themselves. See `gearing.rs`.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "AUTO BOX",
    half: Vec3::new(0.065, 0.045, 0.075),
    kg: 3.8,
    called: "the automatic gearbox",
    title: "Automatic gearbox",
    sort: "a fat three-speed gearbox with a pump and a cooler of its own",
};
