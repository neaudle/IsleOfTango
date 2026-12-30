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
            build(Kind::Fish, 2.0, 1.12, 0.58, 0.2, [0x4a7391, 0xf2f0e6, 0x22384a, 0xb8482f, 0xdca83a, 0x40444a], Extra::Cap(0xe8e4d8))
                .with_face(face(0x70c0a0, Marking::Spots, 0xe88674, Hair::Sweep, 0.3, 0.7, false))
                .wearing(Cut::Vest, 0xe8e4d8),
        ),
    ]
}
