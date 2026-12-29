// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Two rubber belts and the gear that steers with them, folded and strapped
//! together. See `belts.rs`.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "TRACKS",
    half: Vec3::new(0.13, 0.085, 0.19),
    kg: 7.0,
    called: "the tracks",
    title: "Rubber tracks",
    sort: "a pair of ribbed rubber belts, folded up and strapped together",
};
