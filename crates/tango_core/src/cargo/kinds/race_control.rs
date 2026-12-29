// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A racing model's motor controller. See `gearing.rs`.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "RACE CONTROL",
    half: Vec3::new(0.035, 0.013, 0.025),
    kg: 0.3,
    called: "the racing controller",
    title: "Racing controller",
    sort: "a racing model's motor controller in shrink-wrap, with fat bare leads",
};
