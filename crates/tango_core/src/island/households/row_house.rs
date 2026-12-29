// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Inga makes the straps the planks go out in. Tolle counts logs, and has
//! never got the same number twice.

use super::*;
use crate::island::stavewick;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::at(world, 1734.4, 1935.4);
    vec![
        home.person(
            "Inga",
            "stitches the straps for the timber",
            build(Kind::Hare, 1.86, 1.0, 0.3, 0.35, [0x6f7f8c, 0xe8ecec, 0x46525c, 0x2f3a44, 0xc8553a, 0x3a4048], Extra::Apron(0x8a6a48))
                .with_face(face(0xc87a30, Marking::Spots, 0x4c5a66, Hair::Long, 0.45, 0.1, false))
                .wearing(Cut::Smock, 0xe8d8b0),
            vec![
                (hm(8.0, 20.0), 45.0, home.chores(&[Look::Line, Look::Barrel, Look::Tank])),
                (hm(11.0, 30.0), 50.0, vec![board(Town::Stavewick, -0.4)]),
                (hm(13.0, 30.0), 45.0, home.chores(&[Look::Tank, Look::Line])),
                (hm(17.0, 50.0), 60.0, vec![fire(world, Town::Stavewick, 3)]),
                indoors(hm(20.0, 30.0)),
            ],
        ),
        home.person(
            "Tolle",
            "is eight, and counting the logs",
            build(Kind::Hare, 1.24, 0.92, 0.35, 0.0, [0x8c98a0, 0xf4f4ee, 0x5a666e, 0x3a4650, 0xe0a030, 0x4a4a54], Extra::Beanie(0xb8322a))
                .with_face(face(0xc87a30, Marking::Blaze, 0xf4f4ee, Hair::Shag, 0.65, 0.2, false))
                .wearing(Cut::Baggy, 0x2a78a8),
            vec![
                (hm(10.0, 40.0), 35.0, vec![(stavewick::at((-1.0, 12.4), (-1.0, 14.5), Act::Stand), "counting the logs"), home.step(-1.0, "adding up")]),
                indoors(hm(12.0, 40.0)),
                (hm(14.0, 30.0), 35.0, vec![(stavewick::at((-1.0, 12.4), (-1.0, 14.5), Act::Stand), "counting the logs again"), fire(world, Town::Stavewick, 6)]),
                indoors(hm(18.0, 30.0)),
            ],
        )
        .young(),
    ]
}
