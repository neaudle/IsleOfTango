// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Marit has more washing than line. Most of it is Pim's.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::at(world, 2723.8, 2442.4);
    let washing = Home::at(world, 2741.9, 2449.4);
    vec![
        home.person(
            "Marit",
            "builds and mends window frames",
            build(Kind::Canine, 1.98, 1.12, 0.52, 0.3, [0x5a4a42, 0xdccab4, 0x34291f, 0x7a3a2a, 0x5f8a5a, 0x3a3f48], Extra::Apron(0xc8a878))
                .with_face(face(0x7ac070, Marking::Blaze, 0xdccab4, Hair::Shag, 0.35, 0.2, false))
                .wearing(Cut::Overalls, 0xe0d0a0),
            vec![
                (hm(8.0, 10.0), 45.0, home.chores(&[Look::Line, Look::Woodpile, Look::Barrel])),
                (hm(12.0, 0.0), 60.0, vec![home.step(1.0, "calling Pim in to eat")]),
                (hm(14.0, 10.0), 45.0, home.chores(&[Look::Woodpile, Look::Line])),
                (hm(17.0, 50.0), 60.0, vec![washing.call(-1.0, "sharing out the evening")]),
                indoors(hm(20.0, 20.0)),
            ],
        ),
        home.person(
            "Pim",
            "is nine, and in charge",
            build(Kind::Canine, 1.3, 0.9, 0.6, 0.0, [0x7a665a, 0xecdcc8, 0x453830, 0x9a4a34, 0xd8b03a, 0x3f5a6a], Extra::Beanie(0xc84a3a))
                .with_face(face(0x7ac070, Marking::Blaze, 0xecdcc8, Hair::Shag, 0.6, 0.4, true))
                .wearing(Cut::Baggy, 0xf0ead8),
            vec![
                (hm(11.0, 30.0), 26.0, vec![knot(2736.0, 2464.0, 0, "finding out who can stand on one leg"), knot(2712.0, 2434.0, 0, "looking at something in the grass"), knot(2760.0, 2446.0, 0, "deciding what the game is")]),
                indoors(hm(13.0, 20.0)),
                (hm(14.0, 50.0), 26.0, vec![knot(2736.0, 2464.0, 0, "finding out who can stand on one leg"), knot(2712.0, 2434.0, 0, "looking at something in the grass"), knot(2760.0, 2446.0, 0, "deciding what the game is")]),
                indoors(hm(19.0, 10.0)),
            ],
        )
        .young(),
    ]
}
