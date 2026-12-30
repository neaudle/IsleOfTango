// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A length of driftwood, for the fire (`hearth.rs`). Short enough to lie on
//! the bed between the rails, and heavy enough that half a dozen of them
//! weigh as much as the rover does.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "DRIFTWOOD",
    half: Vec3::new(0.065, 0.06, 0.26),
    kg: 4.0,
    called: "the driftwood",
    title: "Driftwood",
    sort: "salt-dry, burns blue at the edges",
};
