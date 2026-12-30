// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A very small yellow hard hat. It fits Chompy (`rover/parts.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "HARD HAT",
    half: Vec3::new(0.05, 0.032, 0.062),
    kg: 0.3,
    called: "the hard hat",
    title: "Hard hat",
    sort: "one size, small",
};
