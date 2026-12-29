// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A lidded tub of flour.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "FLOUR",
    half: Vec3::new(0.13, 0.12, 0.13),
    kg: 6.0,
    called: "the flour tub",
    title: "Flour tub",
    sort: "enamelled steel with a clamped lid",
};
