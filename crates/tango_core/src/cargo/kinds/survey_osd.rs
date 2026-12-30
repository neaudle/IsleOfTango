// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "SURVEY OSD",
    half: Vec3::new(0.045, 0.017, 0.025),
    kg: 0.24,
    called: "the survey OSD",
    title: "Survey OSD",
    sort: "a driving display with two extra signal inputs",
};
