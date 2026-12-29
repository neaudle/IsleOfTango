// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Sten and Lusa spin and knit what Bram cards. She sits by the fire to do
//! it whenever the weather lets her.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::at(world, 5375.4, 2435.8);
    vec![
        home.person(
            "Sten",
            "spins the Ramsfold wool",
            build(Kind::Canine, 2.24, 1.3, 0.48, 0.45, [0x4a4038, 0xd8c8a8, 0x2c2520, 0x2c2520, 0xb0a07a, 0x4a4a3c], Extra::Beanie(0x7a3a2c))
                .with_face(face(0xc8c050, Marking::Mask, 0x2f2822, Hair::Shag, 0.0, 0.2, true))
                .wearing(Cut::Vest, 0x6a4a30),
            vec![
                (hm(8.0, 0.0), 40.0, home.chores(&[Look::Woodpile, Look::Tank, Look::Barrel])),
                (hm(11.0, 10.0), 60.0, vec![fire(world, Town::Ramsfold, 4)]),
                (hm(13.0, 0.0), 40.0, home.chores(&[Look::Woodpile, Look::Tank])),
                stall(world, "Sten",hm(14.0, 20.0)),
                (hm(17.0, 40.0), 60.0, vec![fire(world, Town::Ramsfold, 1)]),
                indoors(hm(21.0, 0.0)),
            ],
        ),
        home.person(
            "Lusa",
            "knits for both islands",
            build(Kind::Hare, 1.8, 0.98, 0.3, 0.4, [0xe8d4b4, 0xfaf2e2, 0x9a7e5c, 0xb06a48, 0x7a4a7a, 0x5a5048], Extra::Scarf(0x4f9a8a))
                .with_face(face(0x4a8a4a, Marking::Spots, 0xc4a884, Hair::Long, 0.5, 0.0, false))
                .wearing(Cut::Jumper, 0xf0d070),
            vec![
                (hm(7.0, 40.0), 60.0, vec![fire(world, Town::Ramsfold, 0)]),
                // Over on the 12.00 with her tape, and back on the 14.00.
                (hm(9.0, 10.0), 270.0, vec![slip(false, 1, "measuring Odde for a jumper")]),
                (hm(13.0, 38.0), 60.0, vec![fire(world, Town::Ramsfold, 0)]),
                indoors(hm(20.0, 20.0)),
            ],
        ),
    ]
}
