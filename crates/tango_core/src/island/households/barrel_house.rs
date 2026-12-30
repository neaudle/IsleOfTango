// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Bram cards the wool that Sten spins, and a good deal of it stays on him.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Barrel House");
    vec![home.person(
        "Bram",
        "cards the wool for Sten",
        build(Kind::Bear, 2.1, 1.3, 0.05, 0.5, [0xa98a63, 0xe6d8bd, 0x4a3a28, 0xa98a63, 0x55663a, 0x3a3d40], Extra::Apron(0x6e5a44))
            .with_face(face(0x5a9ac0, Marking::Plain, 0x7d6242, Hair::Bare, 0.3, 0.0, false))
            .wearing(Cut::Jumper, 0xd8c48a),
        vec![
            (hm(7.0, 30.0), 45.0, home.chores(&[Look::Woodpile, Look::Tank])),
            (hm(11.0, 0.0), 60.0, vec![home.step(1.0, Act::Sort)]),
            (hm(14.0, 0.0), 45.0, home.chores(&[Look::Line, Look::Barrel])),
            (hm(16.0, 30.0), 60.0, vec![home.step(-1.0, Act::Sip)]),
            indoors(hm(18.0, 30.0)),
        ],
    )]
}
