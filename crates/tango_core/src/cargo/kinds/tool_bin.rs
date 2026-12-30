// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! An open box for the lid that small things stand in. See `game/bin.rs`.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "TOOL BIN",
    half: Vec3::new(0.132, 0.055, 0.083),
    kg: 1.3,
    called: "the tool bin",
    title: "Tool bin",
    sort: "an open steel box with a handle at each end",
};
