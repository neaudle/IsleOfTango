// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Edda walks the tideline at Wrack Sands.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Tide House");
    vec![
        home.person(
            "Edda",
            build(Kind::Canine, 1.86, 1.02, 0.55, 0.35, [0x9aa0a0, 0xe9e6da, 0x4d5558, 0xd8d6cc, 0xd98a2b, 0x46525c], Extra::Scarf(0x2f7f86))
                .with_face(face(0x5fb0a8, Marking::Mask, 0x5e676b, Hair::Long, 0.35, 0.5, false))
                .wearing(Cut::Smock, 0xe9e6da),
        ),
    ]
}
