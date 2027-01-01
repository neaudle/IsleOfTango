// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "KOLIKKO",
    half: Vec3::new(0.105, 0.019, 0.105),
    kg: 0.16,
};
