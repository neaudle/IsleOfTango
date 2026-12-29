// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A petrol generator for the lid. See `engine.rs`.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "GENERATOR",
    half: Vec3::new(0.07, 0.07, 0.095),
    kg: 5.2,
    called: "the generator",
    title: "Generator",
    sort: "a two-stroke engine and a dynamo in one frame",
};
