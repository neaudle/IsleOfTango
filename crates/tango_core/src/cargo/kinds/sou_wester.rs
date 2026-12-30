// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! An oilskin hat for foul weather, cut to fit nobody in particular (`rover/parts.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "SOU'WESTER",
    half: Vec3::new(0.075, 0.04, 0.092),
    kg: 0.3,
    called: "the sou'wester",
    title: "Sou'wester",
    sort: "oilskin, long at the back, for the rain",
};
