// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A sack of carded wool: next to no weight and a great deal of room.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "WOOL",
    half: Vec3::new(0.145, 0.12, 0.18),
    kg: 1.8,
    called: "the wool sack",
    title: "Wool sack",
    sort: "jute, stuffed tight",
};
