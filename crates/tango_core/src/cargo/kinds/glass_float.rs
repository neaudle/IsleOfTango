// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A fishing float of old blown glass, off a net nobody has hauled for centuries.
//! It is thicker than it looks. Round (`cargo/round.rs`), and it comes in after a
//! gale (`wrack.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "GLASS FLOAT",
    half: Vec3::new(0.145, 0.145, 0.145),
    kg: 1.6,
};
