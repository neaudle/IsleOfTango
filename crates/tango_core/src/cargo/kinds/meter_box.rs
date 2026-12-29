// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! More places on the panel to put a meter. See `panel.rs`.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "METERS",
    half: Vec3::new(0.055, 0.0125, 0.035),
    kg: 0.6,
    called: "the meter box",
    title: "Meter box",
    sort: "a survey vehicle's telemetry box with a new lead",
};
