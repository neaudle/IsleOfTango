// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A loose stone off a bank, the size of a loaf. A cooler on stock springs
//! scrapes its belly over one; jacked up a notch it clears. A wheel that meets one kicks it up the road and is pulled aside.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "STONE",
    half: Vec3::new(0.075, 0.046, 0.09),
    kg: 5.0,
    called: "a loose stone",
    title: "Loose stone",
    sort: "grey basalt, lichen on the weather side",
};
