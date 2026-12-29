// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Two dog clutches and the solenoids that throw them. See `kit.rs`.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "DIFF LOCKS",
    half: Vec3::new(0.085, 0.04, 0.06),
    kg: 1.2,
    called: "the diff locks",
    title: "Diff locks",
    sort: "two dog clutches and their solenoids, off a field buggy",
};
