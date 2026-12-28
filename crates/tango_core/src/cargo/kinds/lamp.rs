// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A brass signal lamp, heavy for its size.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "LAMP",
    half: Vec3::new(0.07, 0.11, 0.07),
    kg: 2.6,
    called: "the signal lamp",
    title: "Signal lamp",
    sort: "brass, glass still whole",
};
