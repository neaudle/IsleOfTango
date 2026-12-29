// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Brant and Eyla have the far end of Ramsfold to themselves, and walk
//! down when that gets quiet.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::at(world, 5509.5, 2388.8);
    let top = Home::at(world, 5484.5, 2383.6);
    vec![
        home.person(
            "Brant",
            "splits wood for the wool shed",
            build(Kind::Dragon, 2.3, 1.42, 0.56, 0.5, [0x5a5f4a, 0xd6d6b8, 0x34382a, 0x22261c, 0x8a5a3a, 0x3a3a34], Extra::None)
                .with_face(face(0xd8d060, Marking::Stripes, 0x3c4030, Hair::Bare, -0.1, 0.2, true))
                .wearing(Cut::Vest, 0xd0b080),
            vec![
                (hm(8.0, 0.0), 50.0, home.chores(&[Look::Woodpile, Look::Tank])),
                (hm(12.0, 0.0), 50.0, vec![board(Town::Ramsfold, -0.5)]),
                (hm(14.0, 10.0), 50.0, home.chores(&[Look::Woodpile, Look::Tank])),
                (hm(15.0, 20.0), 120.0, super::super::at_bench(world, 1, -0.5).map(|spot| (spot, "mending something at the works")).into_iter().collect()),
                (hm(17.0, 40.0), 70.0, vec![top.call(-1.0, "waiting to see if there is bread left")]),
                indoors(hm(20.0, 50.0)),
            ],
        ),
        home.person(
            "Eyla",
            "writes letters to people she has never met",
            build(Kind::Hare, 1.86, 0.9, 0.3, 0.25, [0xe0b8a0, 0xfcf0e6, 0x9a6a54, 0x6a3a3a, 0x5a6aa0, 0x40424e], Extra::Scarf(0xd8dce8))
                .with_face(face(0x8a50a0, Marking::Spots, 0xbc9078, Hair::Long, 0.25, 0.1, false))
                .wearing(Cut::Coat, 0xd8dce8),
            vec![
                (hm(9.0, 0.0), 50.0, home.chores(&[Look::Line, Look::Tank])),
                (hm(12.0, 10.0), 60.0, vec![board(Town::Ramsfold, 1.3)]),
                (hm(14.0, 20.0), 60.0, vec![home.step(-1.0, "writing to somebody far away")]),
                (hm(17.0, 40.0), 70.0, vec![top.call(0.4, "reading Solveig a letter")]),
                indoors(hm(20.0, 50.0)),
            ],
        ),
    ]
}
