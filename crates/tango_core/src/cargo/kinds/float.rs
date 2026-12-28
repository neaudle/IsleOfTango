// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A glass net float in its rope sling, off somebody's gear.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "FLOAT",
    half: Vec3::new(0.095, 0.095, 0.095),
    kg: 0.9,
    called: "the glass float",
    title: "Glass net float",
    sort: "green glass in a rope sling",
};
