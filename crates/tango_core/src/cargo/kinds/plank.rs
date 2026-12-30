// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A board, nearly twice as long as the rover. Narrow enough for its jaws.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "BOARD",
    half: Vec3::new(0.14, 0.016, 0.65),
    kg: 2.6,
    called: "the board",
    title: "Board",
    sort: "good timber, sea-worn",
};
