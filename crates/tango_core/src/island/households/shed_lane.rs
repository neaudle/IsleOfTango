// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tamsin shears, and rests her back between seasons. Hollis moved over
//! from Saltgrass for the quiet, and talks the whole time.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::at(world, 5465.3, 2390.4);
    vec![
        home.person(
            "Tamsin",
            "shears, in the season for it",
            build(Kind::Dragon, 1.96, 1.38, 0.55, 0.3, [0xa8674a, 0xeed6b4, 0x5c3424, 0x3a2620, 0x4a6440, 0x3c3a34], Extra::Cap(0xe0d6bc))
                .with_face(face(0xe8d050, Marking::Stripes, 0x6f3c28, Hair::Crest, 0.05, 0.5, true))
                .wearing(Cut::Overalls, 0xe0d6bc),
            vec![
                (hm(8.0, 30.0), 40.0, home.chores(&[Look::Tank, Look::Barrel])),
                (hm(12.0, 10.0), 60.0, vec![fire(world, Town::Ramsfold, 2)]),
                (hm(14.0, 0.0), 40.0, home.chores(&[Look::Barrel, Look::Tank])),
                (hm(18.0, 0.0), 60.0, vec![fire(world, Town::Ramsfold, 2)]),
                indoors(hm(21.0, 0.0)),
            ],
        ),
        home.person(
            "Hollis",
            "moved here for the quiet",
            build(Kind::Canine, 2.1, 0.86, 0.68, 0.1, [0xd89a5a, 0xfaeedc, 0x4a2c1c, 0x7a3a20, 0x5a4f8a, 0x2f3440], Extra::None)
                .with_face(face(0x58b8c8, Marking::Plain, 0xa86a38, Hair::Long, 0.3, 0.1, false))
                .wearing(Cut::Coat, 0xe8d8b0),
            vec![
                (hm(9.0, 40.0), 45.0, vec![home.step(-1.0, "enjoying the quiet")]),
                (hm(12.0, 20.0), 60.0, vec![fire(world, Town::Ramsfold, 3)]),
                (hm(14.0, 10.0), 45.0, vec![home.step(-1.0, "enjoying the quiet")]),
                (hm(18.0, 10.0), 60.0, vec![fire(world, Town::Ramsfold, 3)]),
                indoors(hm(21.0, 50.0)),
            ],
        ),
    ]
}
