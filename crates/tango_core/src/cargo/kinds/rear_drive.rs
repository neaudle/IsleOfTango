// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A differential, its two half-shafts and the coupling that bolts to the
//! drive. See `kit.rs`.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "SECOND DRIVE",
    half: Vec3::new(0.17, 0.045, 0.075),
    kg: 2.4,
    called: "the second drive",
    title: "Second drive",
    sort: "a differential and its half-shafts, greased and wired to a slat",
};
