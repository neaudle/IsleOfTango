// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A pair of floats that go along the flanks (`rover/parts.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "FLOATS",
    half: Vec3::new(0.13, 0.065, 0.34),
    kg: 3.4,
    called: "the floats",
    title: "Floats",
    sort: "a pair, off a small seaplane",
};
