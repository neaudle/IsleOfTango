// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Ragna has the best view in Stavewick and makes full use of it.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::at(world, 1739.7, 2009.6);
    vec![home.person(
        "Ragna",
        "sees everything that comes over the pass",
        build(Kind::Hare, 1.74, 1.08, 0.32, 0.6, [0xd8cfc0, 0xfaf6ec, 0xa89c88, 0xe8e4da, 0x3a5a7a, 0x504a48], Extra::Scarf(0xb8322a))
            .with_face(face(0x5a7ac0, Marking::Stripes, 0xb0a48e, Hair::Long, 0.25, 0.6, false))
            .wearing(Cut::Coat, 0xe0d0a8),
        vec![
            (hm(8.0, 0.0), 40.0, home.chores(&[Look::Barrel, Look::Woodpile])),
            (hm(10.0, 30.0), 60.0, vec![home.step(1.0, "keeping an eye on the yard")]),
            (hm(13.0, 0.0), 40.0, home.chores(&[Look::Woodpile, Look::Barrel])),
            (hm(15.0, 30.0), 60.0, vec![home.step(-1.0, "keeping an eye on the pass")]),
            indoors(hm(19.0, 40.0)),
        ],
    )]
}
