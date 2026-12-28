// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A light open fish tote.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "TOTE",
    half: Vec3::new(0.1, 0.07, 0.15),
    kg: 0.9,
    called: "the fish tote",
    title: "Fish tote",
    sort: "open plastic tote",
};
