// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A squat drum of lamp oil: the weight of it is low, and it still rolls.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "LAMP OIL",
    half: Vec3::new(0.095, 0.105, 0.095),
    kg: 4.2,
    called: "the lamp oil",
    title: "Drum of lamp oil",
    sort: "tinned iron, a brass tap at the foot",
};
