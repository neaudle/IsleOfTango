// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Split spruce, tied twice round with cord, to go on somebody's woodpile.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "FIREWOOD",
    half: Vec3::new(0.14, 0.11, 0.18),
    kg: 4.4,
    called: "the firewood",
    title: "Firewood",
    sort: "split spruce, tied in a bundle",
};
