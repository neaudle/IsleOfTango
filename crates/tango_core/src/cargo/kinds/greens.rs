// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A slatted crate of salad greens.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "GREENS",
    half: Vec3::new(0.11, 0.075, 0.15),
    kg: 2.4,
    called: "the crate of greens",
    title: "Crate of greens",
    sort: "slatted crate, damp moss",
};
