// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Solveig moved up the hill to get away from the sheep. The sheep like it
//! up there too.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::at(world, 5484.5, 2383.6);
    vec![
        home.person(
            "Solveig",
            "bakes flatbread for the far end",
            build(Kind::Canine, 2.12, 1.32, 0.5, 0.4, [0xf0e4d0, 0xfdf9f0, 0xa89878, 0xc8a060, 0x4a6a8a, 0x44484c], Extra::Apron(0xf4f0e4))
                .with_face(face(0x5a9ac0, Marking::Plain, 0xd0c4ac, Hair::Sweep, 0.35, 0.35, false))
                .wearing(Cut::Jumper, 0xf4f0e4),
            vec![
                (hm(7.0, 40.0), 45.0, home.chores(&[Look::Woodpile, Look::Barrel])),
                (hm(11.0, 20.0), 60.0, vec![home.step(1.0, "letting the bread cool")]),
                (hm(13.0, 50.0), 45.0, home.chores(&[Look::Woodpile, Look::Barrel])),
                (hm(17.0, 30.0), 70.0, vec![home.step(1.0, "seeing off a ewe that is not there")]),
                indoors(hm(20.0, 30.0)),
            ],
        ),
    ]
}
