// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "AIR GAUGE",
    half: Vec3::new(0.04, 0.018, 0.024),
    kg: 0.15,
    called: "the air gauge",
    title: "Air gauge",
    sort: "a pressure sender for the common tyre line",
};
