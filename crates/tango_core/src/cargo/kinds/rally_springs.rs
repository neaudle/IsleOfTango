// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Short stiff springs that keep a rover flat in a bend (`rover/parts.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "RALLY SPRINGS",
    half: Vec3::new(0.09, 0.045, 0.11),
    kg: 1.6,
};
