// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Hesper worked the ferry before Halla did, and has opinions about it.
//! Toma, her grandson, mends nets for anybody who asks.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Bay Corner");
    vec![
        home.person(
            "Hesper",
            "ran the Narrows ferry before Halla",
            build(Kind::Dragon, 1.82, 1.2, 0.7, 0.65, [0x9a8fa6, 0xe8e0d8, 0x5a5266, 0xd8d4cc, 0x6b3f4a, 0x3a3640], Extra::Scarf(0xd9a441))
                .with_face(face(0xe0b040, Marking::Spots, 0x776a88, Hair::Long, 0.25, 0.7, false))
                .wearing(Cut::Coat, 0xd9a441),
            vec![
                (hm(7.0, 40.0), 60.0, vec![home.step(1.0, "seeing who is up")]),
                (hm(9.0, 30.0), 60.0, vec![fire(world, Town::Saltgrass, 0)]),
                (hm(13.0, 40.0), 60.0, vec![home.step(1.0, "watching the road go by")]),
                (hm(16.0, 10.0), 60.0, vec![fire(world, Town::Saltgrass, 0)]),
                inn(world, hm(20.0, 30.0)),
                indoors(hm(22.0, 35.0)),
            ],
        ),
        home.person(
            "Toma",
            "mends nets for anybody who asks",
            build(Kind::Dragon, 2.28, 0.88, 0.66, 0.35, [0x5d6f8f, 0xdfe3e6, 0x2f3a52, 0x23293a, 0xb8693a, 0x3b3f36], Extra::None)
                .with_face(face(0x7ec8e0, Marking::Blaze, 0xdfe3e6, Hair::Shag, -0.05, 0.3, true))
                .wearing(Cut::Vest, 0x2f3a52),
            vec![
                (hm(8.0, 20.0), 35.0, home.chores(&[Look::Woodpile, Look::Tank])),
                // The nets are at the slip, and so is the company: out on the
                // midday truck with Aud and Joss and home on the evening one.
                (hm(10.0, 50.0), 500.0, vec![day_out(33.4, Act::Sort, "going over a net on the slip")]),
                (hm(17.0, 25.0), 60.0, vec![fire(world, Town::Saltgrass, 1)]),
                inn(world, hm(20.0, 36.0)),
                indoors(hm(22.0, 40.0)),
            ],
        ),
    ]
}
