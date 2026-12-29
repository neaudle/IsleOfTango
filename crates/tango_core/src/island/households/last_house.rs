// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Gorm has the last house on the street and the best view of the bay. Lalla
//! is staying with him until the boat goes.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::at(world, 2769.8, 2434.5);
    let dinghy = Home::at(world, 2747.5, 2435.5);
    vec![
        home.person(
            "Gorm",
            "fished the bay for fifty years",
            build(Kind::Bear, 2.2, 1.24, 0.05, 0.7, [0xc8c8c4, 0xf2f2ee, 0x80807c, 0xc8c8c4, 0x3a4a60, 0x403c38], Extra::Cap(0x3a4a60))
                .with_face(face(0x6a90b0, Marking::Plain, 0xa8a8a4, Hair::Bare, 0.2, 0.3, false))
                .wearing(Cut::Jumper, 0xd8d4c8),
            vec![
                (hm(7.0, 0.0), 70.0, vec![home.step(1.0, "watching the bay")]),
                (hm(12.0, 40.0), 70.0, vec![home.step(1.0, "watching the bay")]),
                (hm(18.0, 0.0), 70.0, vec![dinghy.call(-1.0, "telling them how it used to be done")]),
                indoors(hm(20.0, 30.0)),
            ],
        ),
        home.person(
            "Lalla",
            "is staying with her grandfather",
            build(Kind::Bear, 1.24, 1.0, 0.06, 0.1, [0xa07a5a, 0xf0e0c8, 0x64483a, 0x5a3426, 0xb84a6a, 0x3a4a4a], Extra::Scarf(0xf0e0b0))
                .with_face(face(0x6a90b0, Marking::Mask, 0x7a5a44, Hair::Long, 0.4, 0.2, false))
                .wearing(Cut::Baggy, 0xf0e0b0),
            vec![
                (hm(11.0, 30.0), 26.0, vec![knot(2736.0, 2464.0, 4, "finding out who can stand on one leg"), knot(2712.0, 2434.0, 4, "looking at something in the grass"), knot(2760.0, 2446.0, 4, "deciding what the game is")]),
                indoors(hm(13.0, 20.0)),
                (hm(14.0, 50.0), 26.0, vec![knot(2736.0, 2464.0, 4, "finding out who can stand on one leg"), knot(2712.0, 2434.0, 4, "looking at something in the grass"), knot(2760.0, 2446.0, 4, "deciding what the game is")]),
                indoors(hm(19.0, 20.0)),
            ],
        )
        .young(),
    ]
}
