// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A pressure washer for the lid. See `game/washer.rs`.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "WASHER",
    half: Vec3::new(0.065, 0.075, 0.085),
    kg: 5.6,
    called: "the pressure washer",
    title: "Pressure washer",
    sort: "a water tank, a pump and a wand on a reel of hose",
};
