// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! An umbrella. Up, it goes along the ground like a ball (`cargo/round.rs`)
//! with a wind behind it. `people/brolly.rs` has the wind.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "UMBRELLA",
    half: Vec3::new(0.4, 0.4, 0.4),
    kg: 0.9,
    called: "the umbrella",
    title: "Umbrella",
    sort: "waxed cotton on eight steel ribs, patched",
};
