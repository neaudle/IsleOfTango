// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Nils mends Ramsfold's fences. Kesi is seven and is, she says, helping.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::at(world, 5394.2, 2429.2);
    vec![
        home.person(
            "Nils",
            "mends Ramsfold's fences",
            build(Kind::Bear, 2.04, 1.1, 0.06, 0.2, [0x6a4630, 0xe0c8a0, 0x3a261a, 0x6a4630, 0x3a5f80, 0x54503f], Extra::None)
                .with_face(face(0x6ab04a, Marking::Blaze, 0xe0c8a0, Hair::Shag, 0.35, 0.3, false))
                .wearing(Cut::Vest, 0xd8a850),
            vec![
                (hm(7.0, 20.0), 35.0, home.chores(&[Look::Woodpile, Look::Tank])),
                (hm(12.0, 0.0), 50.0, vec![board(Town::Ramsfold, 0.5)]),
                (hm(13.0, 50.0), 35.0, home.chores(&[Look::Woodpile, Look::Tank])),
                (hm(17.0, 10.0), 60.0, vec![fire(world, Town::Ramsfold, 5)]),
                indoors(hm(19.0, 30.0)),
            ],
        ),
        home.person(
            "Kesi",
            "is seven, and helping",
            build(Kind::Bear, 1.16, 1.0, 0.08, 0.0, [0x9a6a44, 0xf0dcb8, 0x5a3a24, 0x9a6a44, 0xe08a2c, 0x3a4a5a], Extra::Beanie(0x4f9a8a))
                .with_face(face(0x6ab04a, Marking::Mask, 0x6f4a2e, Hair::Shag, 0.6, 0.0, false))
                .wearing(Cut::Baggy, 0xf4e4b0),
            vec![
                (hm(11.0, 40.0), 40.0, vec![home.step(1.0, "guarding the step"), fire(world, Town::Ramsfold, 6)]),
                (hm(13.0, 10.0), 150.0, vec![football(world, Town::Ramsfold, 0)]),
                (hm(15.0, 30.0), 40.0, vec![fire(world, Town::Ramsfold, 6), home.step(1.0, "guarding the step")]),
                indoors(hm(18.0, 50.0)),
            ],
        )
        .young(),
    ]
}
