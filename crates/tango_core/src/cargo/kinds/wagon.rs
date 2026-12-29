// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The depot's wagon: a low bed with boards round it on four fat tyres. It
//! is a loose thing like the rest, only one that rolls, holds other loose
//! things and can be towed (`wagon.rs` beside `cargo.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "WAGON",
    half: Vec3::new(0.23, 0.035, 0.38),
    kg: 11.0,
    called: "the wagon",
    title: "Yard wagon",
    sort: "plank bed, steel frame, four odd wheels",
};
