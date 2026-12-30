// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Hay, trodden into a net and tied, a metre through. No heavier than it has
//! to be, so a rover can roll it about, and round (`cargo/round.rs`), so a
//! hill can too. Sheep come to it wherever it ends up (`flock.rs`).

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "HAY",
    half: Vec3::new(0.5, 0.5, 0.5),
    kg: 14.0,
    called: "the hay",
    title: "Hay",
    sort: "last summer's grass, in an old net",
};
