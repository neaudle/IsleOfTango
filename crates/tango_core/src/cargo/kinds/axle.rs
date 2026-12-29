// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Two wheels on a beam with a length of deck strapped over it: the back
//! end of a six-wheeled cooler. See `kit.rs`.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "AXLE",
    half: Vec3::new(0.30, 0.11, 0.11),
    kg: 5.5,
    called: "the trailing axle",
    title: "Trailing axle",
    sort: "a pair of driven wheels on a beam, off the back of a longer rover",
};
