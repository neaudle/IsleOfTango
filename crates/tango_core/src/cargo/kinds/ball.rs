// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A football, sewn at home out of what there was. Round (`cargo/round.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "BALL",
    half: Vec3::new(0.11, 0.11, 0.11),
    kg: 0.45,
    called: "the football",
    title: "Football",
    sort: "sewn from old survival suits",
};
