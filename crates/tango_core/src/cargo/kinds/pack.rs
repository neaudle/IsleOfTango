// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A big battery for the rover (`kit.rs`), out of a lighthouse.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "PACK",
    half: Vec3::new(0.09, 0.075, 0.14),
    kg: 8.0,
    called: "a big battery",
    title: "Rover battery",
    sort: "a storage pack",
};
