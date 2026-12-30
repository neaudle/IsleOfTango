// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Springs with a hand's breadth more travel in them (`rover/parts.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "LONG SPRINGS",
    half: Vec3::new(0.09, 0.045, 0.18),
    kg: 2.2,
    called: "the long springs",
    title: "Long springs",
    sort: "four in a rack",
};
