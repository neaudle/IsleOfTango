// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Four long springs strapped in a bundle (`kit.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "SPRINGS",
    half: Vec3::new(0.075, 0.06, 0.16),
    kg: 2.2,
    called: "a bundle of springs",
    title: "Rover springs",
    sort: "four coils on their dampers",
};
