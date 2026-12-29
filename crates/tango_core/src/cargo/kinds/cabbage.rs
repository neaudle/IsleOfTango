// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A cabbage, off the stall. Round (`cargo/round.rs`), which is the trouble with it.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "CABBAGE",
    half: Vec3::new(0.11, 0.11, 0.11),
    kg: 1.7,
    called: "the cabbage",
    title: "Cabbage",
    sort: "grown behind a wall, out of the wind",
};
