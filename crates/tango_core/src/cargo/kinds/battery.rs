// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A charger's storage pack: small, dense and worth not dropping.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "BATTERY",
    half: Vec3::new(0.08, 0.075, 0.13),
    kg: 7.0,
    called: "the jetty battery",
    title: "Jetty battery",
    sort: "storage pack",
};
