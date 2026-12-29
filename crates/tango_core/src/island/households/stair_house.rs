// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Aksel turns the offcuts into chairs. Liv sells them to her dolls.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::at(world, 1725.2, 1999.3);
    vec![
        home.person(
            "Aksel",
            "makes chairs from what the mill leaves",
            build(Kind::Canine, 2.02, 0.98, 0.5, 0.4, [0x2f3238, 0xc8c8c4, 0x1c1e22, 0x8a8c90, 0x9a6a3a, 0x3c4a52], Extra::Apron(0x6a5038))
                .with_face(face(0xe0c050, Marking::Mask, 0x202226, Hair::Shag, 0.15, 0.35, true))
                .wearing(Cut::Overalls, 0xb8c0b0),
            vec![
                (hm(8.0, 40.0), 50.0, home.chores(&[Look::Woodpile, Look::Barrel])),
                (hm(12.0, 0.0), 50.0, vec![home.step(1.0, "trying a chair out")]),
                (hm(13.0, 50.0), 50.0, home.chores(&[Look::Woodpile, Look::Barrel])),
                (hm(17.0, 20.0), 60.0, vec![home.step(1.0, "trying the other chair out")]),
                indoors(hm(20.0, 20.0)),
            ],
        ),
        home.person(
            "Liv",
            "is six, and has a shop",
            build(Kind::Canine, 1.12, 0.96, 0.6, 0.0, [0x5a5e66, 0xe8e8e2, 0x34373d, 0x9a9ca0, 0x8a3f5c, 0x4a5a62], Extra::Scarf(0xe0a92e))
                .with_face(face(0xe0c050, Marking::Blaze, 0xe8e8e2, Hair::Sweep, 0.7, 0.3, false))
                .wearing(Cut::Baggy, 0xf0d8c0),
            vec![
                (hm(10.0, 0.0), 60.0, vec![home.step(-1.0, "open for business")]),
                indoors(hm(12.0, 20.0)),
                (hm(14.0, 0.0), 60.0, vec![home.step(-1.0, "open again")]),
                indoors(hm(17.0, 40.0)),
            ],
        )
        .young(),
    ]
}
