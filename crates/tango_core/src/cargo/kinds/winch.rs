// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A drum winch with a grapnel on a cord. See `winch.rs` and `kit.rs`.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "WINCH",
    half: Vec3::new(0.08, 0.04, 0.055),
    kg: 1.9,
    called: "the line winch",
    title: "Line winch",
    sort: "a little drum winch with a grapnel on fourteen metres of cord",
};
