// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's own battery, out of its niche. See `kit.rs`.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "ROVER BATTERY",
    half: Vec3::new(0.03, 0.052, 0.075),
    kg: 3.4,
    called: "the rover's battery",
    title: "Rover battery",
    sort: "a grey case with a yellow band and one strap to undo",
};
