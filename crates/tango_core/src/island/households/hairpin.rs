// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Sigrun plants two for every one that comes down, and lives at the bend
//! where she can hear the wood.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::at(world, 1658.6, 1959.2);
    vec![home.person(
        "Sigrun",
        "plants two trees for every one sawn",
        build(Kind::Dragon, 2.2, 1.02, 0.75, 0.3, [0x9ab89a, 0xf0f2dc, 0x5c7a62, 0x3c5a48, 0x6a4a7a, 0x4c4a3c], Extra::None)
            .with_face(face(0xb05a90, Marking::Spots, 0x6f9478, Hair::Long, 0.4, 0.15, false))
            .wearing(Cut::Smock, 0xd8e0b8),
        vec![
            (hm(8.0, 50.0), 50.0, home.chores(&[Look::Barrel, Look::Tank])),
            (hm(12.0, 10.0), 60.0, vec![home.step(-1.0, "listening to the wood")]),
            (hm(14.0, 10.0), 50.0, home.chores(&[Look::Tank, Look::Barrel])),
            (hm(17.0, 30.0), 60.0, vec![fire(world, Town::Stavewick, 5)]),
            indoors(hm(20.0, 50.0)),
        ],
    )]
}
