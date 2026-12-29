// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A slab off a boulder, nearly as wide as the gap it fell into. Too thick
//! for the claw; a cooler that leans on it can shift it.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "SLAB",
    half: Vec3::new(0.41, 0.16, 0.18),
    kg: 17.0,
    called: "a slab of rock",
    title: "Slab of rock",
    sort: "split off a boulder, white with lime on one side",
};
