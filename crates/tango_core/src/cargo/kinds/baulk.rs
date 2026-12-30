// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Square timber for building with (`works`). The heaviest thing anybody
//! asks the rover to bring, and it hangs over both sides of the lid.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "TIMBER",
    half: Vec3::new(0.11, 0.075, 0.6),
    kg: 10.5,
    called: "the bridge timber",
    title: "Bridge timber",
    sort: "squared baulks, chained together",
};
