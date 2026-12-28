// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's pair of driving lamps on their bracket. See `kit.rs`.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "LAMPS",
    half: Vec3::new(0.16, 0.03, 0.03),
    kg: 0.7,
    called: "the lamp bar",
    title: "Lamp bar",
    sort: "two driving lamps on a bracket",
};
