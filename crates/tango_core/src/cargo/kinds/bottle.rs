// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "BOTTLE",
    half: Vec3::new(0.045, 0.13, 0.045),
    kg: 0.6,
    called: "a bottle with a note in it",
    title: "Bottle",
    sort: "sea-worn glass, corked and waxed",
};
