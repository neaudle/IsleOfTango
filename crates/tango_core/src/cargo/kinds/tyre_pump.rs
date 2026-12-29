// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::Kind;
use glam::Vec3;

pub(super) const KIND: Kind = Kind {
    name: "TYRE PUMP",
    half: Vec3::new(0.04, 0.042, 0.05),
    kg: 0.85,
    called: "the tyre pump",
    title: "Tyre pump",
    sort: "a compressor with a reversing valve and a striped flywheel",
};
