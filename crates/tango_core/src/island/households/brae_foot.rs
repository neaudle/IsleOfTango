// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Hedda's is the first house you come to up the brae, and she knows it.
//! Rafi is hers, and Kesi's best friend.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Brae Foot");
    let kesi = Home::named(world, "Bramble House");
    vec![
        home.person(
            "Hedda",
            "sees everybody who comes up the brae",
            build(Kind::Bear, 1.82, 1.28, 0.06, 0.3, [0xdcb48c, 0xfaeedc, 0x8a6444, 0x7a4a30, 0x3a6a5a, 0x46403c], Extra::Scarf(0xe06a4a))
                .with_face(face(0x6a5030, Marking::Blaze, 0xfaeedc, Hair::Shag, 0.5, 0.3, false))
                .wearing(Cut::Jumper, 0xf0d8a8),
            vec![
                (hm(8.0, 0.0), 45.0, home.chores(&[Look::Line, Look::Barrel, Look::Tank])),
                (hm(12.0, 20.0), 60.0, vec![home.step(1.0, Act::Watch)]),
                (hm(13.0, 40.0), 60.0, vec![kesi.call(-1.0, Act::Stand)]),
                indoors(hm(17.0, 38.0)),
            ],
        ),
        home.person(
            "Rafi",
            "is eight, and faster than Kesi",
            build(Kind::Bear, 1.22, 0.88, 0.08, 0.0, [0xc89a70, 0xf6e8d4, 0x745238, 0x4a2c1e, 0x4a8ac0, 0x40464e], Extra::None)
                .with_face(face(0x6a5030, Marking::Mask, 0x96704e, Hair::Shag, 0.65, 0.1, false))
                .wearing(Cut::Baggy, 0xf4f0e0),
            vec![
                (hm(11.0, 40.0), 40.0, vec![kesi.call(1.0, Act::Stand)]),
                (hm(14.0, 50.0), 130.0, vec![football(world, 4)]),
                (hm(17.0, 0.0), 60.0, vec![kesi.call(1.0, Act::Tinker)]),
                indoors(hm(18.0, 40.0)),
            ],
        )
        .young(),
    ]
}
