// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A parcel in brown paper. The tape is the colour of whoever it is for,
//! and `inspect` names it after them once they are known.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "PARCEL",
    half: Vec3::new(0.09, 0.06, 0.12),
    kg: 1.6,
    called: "a parcel",
    title: "Parcel",
    sort: "brown paper, string and coloured tape",
};
