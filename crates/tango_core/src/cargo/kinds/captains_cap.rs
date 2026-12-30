// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A cap off somebody who came ashore on the Button (`rover/parts.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "CAPTAIN'S CAP",
    half: Vec3::new(0.06, 0.04, 0.075),
    kg: 0.2,
    called: "the captain's cap",
    title: "Captain's cap",
    sort: "white top, gold badge, no captain",
};
