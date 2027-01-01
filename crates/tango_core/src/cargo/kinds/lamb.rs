// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A lamb a long way from its mother. It stands where it is put, and goes wherever it is
//! taken. Once it is back with the others it is theirs (`flock.rs`) and not cargo at all.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "LAMB",
    half: Vec3::new(0.1, 0.17, 0.2),
    kg: 3.2,
};
