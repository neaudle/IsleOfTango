// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The round screen off the rover's nose, lying on its back. See `kit.rs`.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "SCREEN",
    half: Vec3::new(0.08, 0.025, 0.08),
    kg: 0.6,
    called: "the nose screen",
    title: "Nose screen",
    sort: "a round lamp screen in a steel bezel",
};
