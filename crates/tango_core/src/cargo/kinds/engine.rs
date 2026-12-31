// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! An engine to hang on the back of a boat (`boats.rs`): a cowl at one end, a screw at
//! the other, and a tiller that sticks up out of the side it lies on.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "BOAT ENGINE",
    half: Vec3::new(0.12, 0.1, 0.52),
    kg: 6.0,
};
