// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Fat soft tyres with paddles on, four on a strap (`rover/parts.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "BUSH TYRES",
    half: Vec3::new(0.145, 0.145, 0.23),
    kg: 4.2,
    called: "the bush tyres",
    title: "Bush tyres",
    sort: "four on a strap",
};
