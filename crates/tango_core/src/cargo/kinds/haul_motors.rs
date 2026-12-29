// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A stronger drive motor, still strapped to the board it was shipped on. See `kit::motors`.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "MOTOR",
    half: Vec3::new(0.13, 0.045, 0.13),
    kg: 3.6,
    called: "the haul motor",
    title: "Haul motor",
    sort: "a big drive motor off the mainland, strapped to a board",
};
