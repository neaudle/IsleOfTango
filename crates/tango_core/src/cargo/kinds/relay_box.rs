// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Two relays that work one thing on the rover by another. See `panel.rs`.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "RELAYS",
    half: Vec3::new(0.042, 0.015, 0.024),
    kg: 0.4,
    called: "the relay box",
    title: "Relay box",
    sort: "two relays out of a lift, in a box with a clear lid",
};
