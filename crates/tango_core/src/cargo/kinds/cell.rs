// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A power cell out of an old carrier (`island/hulks.rs`). There are only so
//! many. One on the rover is a burst of speed (`rover/parts.rs`), and one in a
//! street lamp is a light (`lamps.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "CELL",
    half: Vec3::new(0.065, 0.085, 0.075),
    kg: 6.0,
};
