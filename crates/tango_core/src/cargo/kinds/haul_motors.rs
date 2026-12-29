// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Four stronger hub motors, still strapped to the board they were shipped
//! on. See `kit::motors`.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "MOTORS",
    half: Vec3::new(0.13, 0.045, 0.13),
    kg: 3.6,
    called: "the haul motors",
    title: "Haul motors",
    sort: "four hub motors off the mainland, strapped to a board",
};
