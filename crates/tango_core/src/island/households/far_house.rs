// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Sorrel lives over the mountain, where the Far Road ends, and goes along the
//! strand after every tide to see what it has brought.

use super::*;
use crate::island::saltgrass::FAR_HOUSE;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, FAR_HOUSE);
    vec![home.person(
        "Sorrel",
        build(Kind::Hare, 1.72, 0.94, 0.05, 0.35, [0x8a5a3a, 0xead8bc, 0x5a3826, 0x4a2c1c, 0x2f6a62, 0x4a4238], Extra::Scarf(0xe0a83a))
            .with_face(face(0x3f8f86, Marking::Blaze, 0xead8bc, Hair::Long, 0.25, 0.2, false))
            .wearing(Cut::Coat, 0xe8dcc0),
    )]
}
