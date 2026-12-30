// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! An empty box, light enough to stack.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "BOX",
    half: Vec3::new(0.09, 0.06, 0.12),
    kg: 1.6,
    called: "an empty box",
    title: "Empty box",
    sort: "brown card and string",
};
