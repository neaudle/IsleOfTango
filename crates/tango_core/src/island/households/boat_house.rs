// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Petra launches her boat whenever the weather lets her, which has been
//! twice.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Boat House");
    vec![
        home.person(
            "Petra",
            "has the only blue boat on the west side",
            build(Kind::Bear, 2.0, 1.12, 0.05, 0.2, [0x704030, 0xe8c8a4, 0x442418, 0x3a2018, 0x3a7ab0, 0x40444a], Extra::Cap(0xe8e4d8))
                .with_face(face(0x70c0a0, Marking::Plain, 0x543022, Hair::Sweep, 0.3, 0.7, false))
                .wearing(Cut::Vest, 0xe8e4d8),
            vec![
                (hm(9.0, 10.0), 50.0, home.chores(&[Look::Woodpile, Look::Tank])),
                (hm(11.0, 50.0), 60.0, vec![home.step(-1.0, "looking at the sky")]),
                (hm(14.0, 0.0), 55.0, home.chores(&[Look::Dinghy, Look::Woodpile])),
                (hm(17.0, 10.0), 60.0, vec![home.step(1.0, "putting up with Iver")]),
                inn(world, hm(19.0, 55.0)),
                indoors(hm(22.0, 20.0)),
            ],
        ),
    ]
}
