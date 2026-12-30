// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Gorm has the last house before the brae and all of the bay under it. Lalla
//! is staying with him until the boat goes.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Last House");
    vec![
        home.person(
            "Gorm",
            build(Kind::Bear, 2.2, 1.24, 0.05, 0.7, [0xc8c8c4, 0xf2f2ee, 0x80807c, 0xc8c8c4, 0x3a4a60, 0x403c38], Extra::Cap(0x3a4a60))
                .with_face(face(0x6a90b0, Marking::Plain, 0xa8a8a4, Hair::Bare, 0.2, 0.3, false))
                .wearing(Cut::Jumper, 0xd8d4c8),
        ),
        home.person(
            "Lalla",
            build(Kind::Bear, 1.24, 1.0, 0.06, 0.1, [0xa07a5a, 0xf0e0c8, 0x64483a, 0x5a3426, 0xb84a6a, 0x3a4a4a], Extra::Scarf(0xf0e0b0))
                .with_face(face(0x6a90b0, Marking::Mask, 0x7a5a44, Hair::Long, 0.4, 0.2, false))
                .wearing(Cut::Baggy, 0xf0e0b0),
        )
        .young(),
    ]
}
