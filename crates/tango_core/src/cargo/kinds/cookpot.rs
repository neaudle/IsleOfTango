// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A big iron pot with a handle over it, for a supper that is eaten out of doors (`feast.rs`).
//! This is one with nothing in it.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "COOKPOT",
    half: Vec3::new(0.17, 0.12, 0.17),
    kg: 3.5,
};
