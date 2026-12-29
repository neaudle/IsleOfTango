// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "DRONE",
    half: Vec3::new(0.12, 0.04, 0.12),
    kg: 0.9,
    called: "the helper drone",
    title: "Helper drone",
    sort: "foam, four rotors and a claw on a cord",
};
