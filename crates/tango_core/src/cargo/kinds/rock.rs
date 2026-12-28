// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A rock half the size of a cooler: far too tall to straddle and nearly
//! its weight, so shoving it is slow work. Go round it, or shift it.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "ROCK",
    half: Vec3::new(0.16, 0.11, 0.18),
    kg: 20.0,
    called: "a fallen rock",
    title: "Fallen rock",
    sort: "grey basalt, one face freshly broken",
};
