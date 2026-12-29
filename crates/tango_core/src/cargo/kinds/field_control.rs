// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A heavy motor controller, all fins. See `gearing.rs`.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "FIELD CONTROL",
    half: Vec3::new(0.06, 0.025, 0.045),
    kg: 2.4,
    called: "the field controller",
    title: "Field controller",
    sort: "a finned motor controller off something that hauled all day",
};
