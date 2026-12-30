// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The Lid: a ship's mooring float, taller than anybody, that somehow sits in
//! the mouth of the Kettle. It is mostly air, so it comes down a mountain at
//! a bounce and not like a rock. It is this big to be made out from the
//! village, eight hundred metres off. Round (`cargo/round.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "LID",
    half: Vec3::new(2.2, 2.2, 2.2),
    kg: 45.0,
    called: "the Lid",
    title: "The Lid",
    sort: "a ship's mooring float, mostly air",
};
