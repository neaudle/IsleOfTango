// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A sack of sheep nuts.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "FEED",
    half: Vec3::new(0.13, 0.07, 0.19),
    kg: 5.2,
    called: "the feed sack",
    title: "Feed sack",
    sort: "stitched canvas",
};
