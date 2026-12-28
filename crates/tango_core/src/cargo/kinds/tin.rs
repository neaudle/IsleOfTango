// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A round lidded dinner tin with a wire handle.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "TIN",
    half: Vec3::new(0.075, 0.065, 0.075),
    kg: 1.3,
    called: "a dinner tin",
    title: "Dinner tin",
    sort: "enamel, with a wire handle",
};
