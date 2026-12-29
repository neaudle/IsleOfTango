// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Hedda's is the first house you come to from the boat, and she knows
//! it. Some afternoons that is not enough, and she goes over to see who is
//! getting on. Rafi is hers, and Kesi's best friend.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::at(world, 5330.4, 2429.5);
    let kesi = Home::at(world, 5394.2, 2429.2);
    vec![
        home.person(
            "Hedda",
            "sees everybody who comes off the boat",
            build(Kind::Bear, 1.82, 1.28, 0.06, 0.3, [0xdcb48c, 0xfaeedc, 0x8a6444, 0x7a4a30, 0x3a6a5a, 0x46403c], Extra::Scarf(0xe06a4a))
                .with_face(face(0x6a5030, Marking::Blaze, 0xfaeedc, Hair::Shag, 0.5, 0.3, false))
                .wearing(Cut::Jumper, 0xf0d8a8),
            vec![
                (hm(8.0, 0.0), 45.0, home.chores(&[Look::Line, Look::Barrel, Look::Tank])),
                stall(world, "Hedda",hm(10.0, 20.0)),
                (hm(12.0, 20.0), 60.0, vec![home.step(1.0, "looking out for the boat")]),
                // Over on the 16.00, all the news, and back on the 18.00.
                (hm(13.0, 40.0), 240.0, vec![slip(false, 1, "hearing the news from the west side")]),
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
                (hm(11.0, 40.0), 40.0, vec![kesi.call(0.0, "asking if Kesi is coming out"), knot(5424.0, 2424.0, 2, "racing whoever will race")]),
                (hm(13.0, 10.0), 150.0, vec![football(world, Town::Ramsfold, 3)]),
                (hm(15.0, 30.0), 40.0, vec![knot(5424.0, 2424.0, 2, "racing whoever will race"), kesi.call(0.0, "asking if Kesi is coming out")]),
                indoors(hm(18.0, 40.0)),
            ],
        )
        .young(),
    ]
}
