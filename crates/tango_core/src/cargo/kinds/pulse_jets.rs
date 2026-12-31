// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A pair of pipes with a fire in them that go along the flanks (`rover/jets.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "PULSEJETS",
    half: Vec3::new(0.125, 0.06, 0.4),
    kg: 4.6,
};
