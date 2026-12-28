// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A wooden paddle, longer than the rack it rides on.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "PADDLE",
    half: Vec3::new(0.055, 0.018, 0.4),
    kg: 1.1,
    called: "the paddle",
    title: "Paddle",
    sort: "wood, longer than your rack",
};
