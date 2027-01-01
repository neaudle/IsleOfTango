// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "GULL WING",
    half: Vec3::new(0.145, 0.066, 0.335),
    kg: 1.45,
};
