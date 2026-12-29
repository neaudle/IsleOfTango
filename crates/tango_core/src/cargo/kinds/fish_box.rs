// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A shallow pine box for split fish.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "FISH",
    half: Vec3::new(0.12, 0.065, 0.17),
    kg: 3.4,
    called: "the fish box",
    title: "Fish box",
    sort: "shallow pine box, rope handles",
};
