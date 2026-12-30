// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The runabout's own short springs (`rover/parts.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "STOCK SPRINGS",
    half: Vec3::new(0.09, 0.045, 0.11),
    kg: 1.4,
    called: "the short springs",
    title: "Short springs",
    sort: "four in a rack",
};
