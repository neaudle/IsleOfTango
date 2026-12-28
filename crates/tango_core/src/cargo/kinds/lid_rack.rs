// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rover's lid rack, off the lid: its rails strapped in a bundle round
//! the rolled mat. See `kit.rs`.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "RACK",
    half: Vec3::new(0.05, 0.035, 0.2),
    kg: 1.8,
    called: "the lid rack",
    title: "Lid rack",
    sort: "steel rails strapped round a rolled mat",
};
