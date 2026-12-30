// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Aud splices rope for half the boats in the bay. Joss came to learn it
//! and has not gone home.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Rope House");
    let drying = Home::named(world, "Drying House");
    let next_door = Home::named(world, "Long Yard");
    vec![
        home.person(
            "Aud",
            "splices rope for the boats",
            build(Kind::Bear, 1.94, 1.3, 0.06, 0.55, [0x8a8f7a, 0xd9d8c4, 0x55584a, 0x6a6e5c, 0x7a4a34, 0x3c4248], Extra::Cap(0x5a6a7a))
                .with_face(face(0xb0c060, Marking::Plain, 0x70755f, Hair::Bare, 0.15, 0.4, false))
                .wearing(Cut::Vest, 0xc8b48a),
            vec![
                (hm(7.0, 50.0), 40.0, home.chores(&[Look::Woodpile, Look::Tank])),
                (hm(9.0, 0.0), 60.0, vec![home.step(1.0, "splicing an eye into a mooring line")]),
                // Rope for the ferry gets spliced where the ferry is.
                (hm(10.0, 30.0), 500.0, vec![day_out(30.6, Act::Sort, "splicing a new line for the ferry")]),
                (hm(17.0, 25.0), 70.0, vec![drying.call(-1.0, "leaning on Osk's wall")]),
                inn(world, hm(20.0, 2.0)),
                indoors(hm(22.0, 5.0)),
            ],
        ),
        home.person(
            "Joss",
            "is learning to splice rope",
            build(Kind::Canine, 2.16, 0.84, 0.7, 0.1, [0xb86a4a, 0xf6e2cc, 0x6a3222, 0x3a2018, 0x3f6a86, 0x2f3338], Extra::Scarf(0xe0c48a))
                .with_face(face(0x60a0d0, Marking::Mask, 0x8a4a34, Hair::Crest, 0.2, 0.1, true))
                .wearing(Cut::Jumper, 0xe0c48a),
            vec![
                (hm(8.0, 30.0), 45.0, vec![home.step(-1.0, "unpicking yesterday's splice")]),
                (hm(10.0, 35.0), 500.0, vec![day_out(28.0, Act::Fish, "fishing, and meant to be splicing")]),
                (hm(17.0, 25.0), 60.0, vec![home.step(-1.0, "unpicking the same splice again")]),
                (hm(20.0, 20.0), 60.0, vec![next_door.call(1.0, "hearing what Fen is building now")]),
                indoors(hm(21.0, 10.0)),
            ],
        ),
    ]
}
