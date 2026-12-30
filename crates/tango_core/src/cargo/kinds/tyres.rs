// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tyres for the rover (`kit.rs`): four of them, let down one inside another and roped.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "TYRES",
    half: Vec3::new(0.14, 0.09, 0.14),
    kg: 4.8,
    called: "a set of tyres",
    title: "Rover tyres",
    sort: "four of them, roped together",
};
