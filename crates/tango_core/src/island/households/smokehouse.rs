// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Haru smokes fish and Mirren eats it. They have been together so long
//! that they stand the same way.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Smokehouse");
    vec![
        home.person(
            "Haru",
            "smokes the fish",
            build(Kind::Canine, 1.72, 1.26, 0.55, 0.6, [0xc98a5a, 0xf5e6d0, 0x6b4028, 0x8a5a38, 0x54606a, 0x3d3a36], Extra::Cap(0x3f6f6a))
                .with_face(face(0x70402a, Marking::Blaze, 0xf5e6d0, Hair::Bare, 0.5, 0.0, false))
                .wearing(Cut::Jumper, 0xd8cdb8),
            vec![
                (hm(8.0, 10.0), 45.0, home.chores(&[Look::DryRack])),
                (hm(12.0, 30.0), 45.0, vec![home.step(1.0, "waiting for the smoke to settle")]),
                (hm(14.0, 10.0), 45.0, home.chores(&[Look::DryRack])),
                (hm(19.0, 30.0), 60.0, vec![fire(world, Town::Saltgrass, 4)]),
                inn(world, hm(20.0, 40.0)),
                indoors(hm(22.0, 25.0)),
            ],
        ),
        home.person(
            "Mirren",
            "tunes the village's radios",
            build(Kind::Dragon, 2.06, 1.3, 0.6, 0.4, [0x7d9a72, 0xe6ead0, 0x46583f, 0x2f4030, 0x8f5a86, 0x35323c], Extra::Scarf(0xc9d36a))
                .with_face(face(0xf08a3a, Marking::Spots, 0x5c7852, Hair::Crest, 0.3, 0.45, true))
                .wearing(Cut::Jumper, 0xe0c070),
            vec![
                (hm(9.0, 50.0), 50.0, vec![home.step(-1.0, "listening for a signal")]),
                (hm(12.0, 45.0), 45.0, vec![home.step(-1.0, "keeping Haru company")]),
                (hm(15.0, 0.0), 45.0, vec![yard(Town::Saltgrass, -0.5)]),
                (hm(20.0, 15.0), 60.0, vec![fire(world, Town::Saltgrass, 5)]),
                indoors(hm(21.0, 25.0)),
            ],
        ),
    ]
}
