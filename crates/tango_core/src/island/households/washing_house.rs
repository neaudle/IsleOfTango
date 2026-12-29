// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Runa keeps the street's accounts. Tuva keeps up with Pim.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::at(world, 2741.9, 2449.4);
    vec![
        home.person(
            "Runa",
            "keeps the street's accounts",
            build(Kind::Hare, 1.88, 1.04, 0.3, 0.5, [0x9a92a2, 0xeeeaf0, 0x565060, 0x4a3a5a, 0x8a3a4a, 0x3a3844], Extra::Scarf(0xb8c8d0))
                .with_face(face(0xc0a030, Marking::Spots, 0x7a7284, Hair::Sweep, 0.05, 0.5, false))
                .wearing(Cut::Coat, 0xb8c8d0),
            vec![
                (hm(8.0, 20.0), 50.0, home.chores(&[Look::Line, Look::Barrel])),
                (hm(11.0, 40.0), 60.0, vec![home.step(1.0, "adding it up again")]),
                (hm(13.0, 40.0), 50.0, home.chores(&[Look::Woodpile, Look::Tank])),
                (hm(17.0, 40.0), 70.0, vec![home.step(-1.0, "sharing out the evening")]),
                indoors(hm(20.0, 30.0)),
            ],
        ),
        home.person(
            "Tuva",
            "is six and a half",
            build(Kind::Hare, 1.14, 0.95, 0.3, 0.05, [0xb8b0bc, 0xf6f2f6, 0x6a6474, 0x6a4a7a, 0x5a9a6a, 0x4a4a5a], Extra::None)
                .with_face(face(0xc0a030, Marking::Spots, 0x9a92a0, Hair::Shag, 0.5, 0.0, false))
                .wearing(Cut::Baggy, 0xf0d060),
            vec![
                (hm(11.0, 30.0), 26.0, vec![knot(2736.0, 2464.0, 2, "finding out who can stand on one leg"), knot(2712.0, 2434.0, 2, "looking at something in the grass"), knot(2760.0, 2446.0, 2, "deciding what the game is")]),
                indoors(hm(13.0, 20.0)),
                (hm(14.0, 50.0), 26.0, vec![knot(2736.0, 2464.0, 2, "finding out who can stand on one leg"), knot(2712.0, 2434.0, 2, "looking at something in the grass"), knot(2760.0, 2446.0, 2, "deciding what the game is")]),
                indoors(hm(18.0, 50.0)),
            ],
        )
        .young(),
    ]
}
