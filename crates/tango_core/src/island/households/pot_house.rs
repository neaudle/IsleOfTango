// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Jory sets pots on the west side and does not discuss Pell's.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::at(world, 2501.4, 2437.7);
    vec![
        home.person(
            "Jory",
            "sets crab pots on the west side",
            build(Kind::Dragon, 1.9, 1.26, 0.58, 0.3, [0xd07a4a, 0xf8e4cc, 0x7a3e24, 0x5a2a1a, 0x34506a, 0x3a3c40], Extra::Beanie(0x34506a))
                .with_face(face(0xf0e060, Marking::Blaze, 0xf8e4cc, Hair::Bare, -0.2, 0.55, true))
                .wearing(Cut::Overalls, 0xf8e4cc),
            vec![
                // Over to the slip on the first truck, where nobody else sets
                // pots, and back on the one that meets the second boat.
                (hm(6.0, 35.0), 500.0, vec![day_out(22.0, Act::Fish, "fishing where Pell has no buoys")]),
                (hm(13.0, 25.0), 30.0, home.chores(&[Look::Pots, Look::Tank])),
                (hm(17.0, 30.0), 60.0, vec![home.step(1.0, "not looking at anybody's buoys")]),
                indoors(hm(20.0, 0.0)),
            ],
        ),
    ]
}
