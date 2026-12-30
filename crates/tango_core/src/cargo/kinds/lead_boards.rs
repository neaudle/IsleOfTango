// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Step boards cast out of old keel, to keep a rover on its feet (`rover/parts.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "LEAD BOARDS",
    half: Vec3::new(0.09, 0.026, 0.12),
    kg: 4.5,
};
