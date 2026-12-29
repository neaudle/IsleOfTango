// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Elke dyes the wool that Sten spins. You can tell by her hands. Davin
//! plays the squeezebox when he thinks nobody is about.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::at(world, 5352.0, 2428.8);
    let sten = Home::at(world, 5375.4, 2435.8);
    vec![
        home.person(
            "Elke",
            "dyes the Ramsfold wool",
            build(Kind::Dragon, 2.08, 1.06, 0.7, 0.35, [0x8a9ab8, 0xeaf0f6, 0x4a3a8a, 0x2a2a4a, 0xd8a0a8, 0x44444e], Extra::Apron(0x8a4a7a))
                .with_face(face(0xe07a9a, Marking::Spots, 0x6a7a9a, Hair::Sweep, 0.3, 0.3, false))
                .wearing(Cut::Smock, 0x8a4a7a),
            vec![
                (hm(8.0, 30.0), 45.0, home.chores(&[Look::Tank, Look::Woodpile])),
                (hm(11.0, 30.0), 60.0, vec![sten.call(0.0, "choosing a colour with Sten and Lusa")]),
                (hm(13.0, 40.0), 50.0, home.chores(&[Look::Woodpile, Look::Tank])),
                stall(world, "Elke",hm(15.0, 10.0)),
                (hm(17.0, 20.0), 70.0, vec![home.step(1.0, "letting her hands dry")]),
                indoors(hm(20.0, 40.0)),
            ],
        ),
        home.person(
            "Davin",
            "plays when he thinks nobody is about",
            build(Kind::Hare, 2.24, 0.88, 0.3, 0.55, [0x6a5a4a, 0xdccfbe, 0x3e342a, 0x2e241c, 0x3f5a4a, 0x383430], Extra::Cap(0x6a4a2a))
                .with_face(face(0x90c0d0, Marking::Mask, 0x4c4034, Hair::Long, 0.0, 0.25, false))
                .wearing(Cut::Coat, 0xc0a070),
            vec![
                (hm(9.0, 40.0), 60.0, vec![home.step(-1.0, "humming something")]),
                (hm(13.0, 40.0), 60.0, vec![home.step(-1.0, "humming the same thing")]),
                (hm(17.0, 50.0), 60.0, vec![fire(world, Town::Ramsfold, 4)]),
                indoors(hm(21.0, 20.0)),
            ],
        ),
    ]
}
