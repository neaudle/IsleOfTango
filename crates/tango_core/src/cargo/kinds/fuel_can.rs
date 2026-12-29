// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A tall can of stove fuel: heavy, and quick to go over on a bend.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "FUEL",
    half: Vec3::new(0.075, 0.12, 0.105),
    kg: 4.6,
    called: "the fuel can",
    title: "Fuel can",
    sort: "red steel can, dented",
};
