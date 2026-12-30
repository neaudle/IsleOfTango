// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Pell fishes for crab and Suzu, her sister, splits and dries what the
//! rest of them catch. There is always something on the rack.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Jetty Road");
    vec![
        home.person(
            "Pell",
            "sets crab pots round the bay",
            build(Kind::Canine, 2.0, 1.2, 0.5, 0.3, [0x6f7479, 0xe9e6df, 0x3a3d42, 0x2a2c30, 0xd06a2c, 0x2d3b46], Extra::Beanie(0xd9d2c0))
                .with_face(face(0x8fd0d8, Marking::Mask, 0x43474c, Hair::Bare, 0.35, 0.0, true))
                .wearing(Cut::Overalls, 0x2d3b46),
            vec![
                (hm(6.0, 30.0), 30.0, home.chores(&[Look::Pots, Look::Dinghy])),
                (hm(9.0, 0.0), 40.0, vec![Spot { act: Act::Write, ..jetty(2640.6, 2538.0) }]),
                (hm(11.0, 20.0), 35.0, home.chores(&[Look::Dinghy, Look::Pots, Look::Woodpile])),
                (hm(16.0, 40.0), 60.0, vec![fire(world, Town::Saltgrass, 4)]),
                indoors(hm(19.0, 20.0)),
            ],
        ),
        home.person(
            "Suzu",
            "splits and dries the catch",
            build(Kind::Canine, 1.78, 0.9, 0.62, 0.15, [0xe6e0d6, 0xfbf8f2, 0x8a8078, 0x9a6a86, 0x3f7a72, 0x4a4f58], Extra::Apron(0xe9dfc8))
                .with_face(face(0xc06a8c, Marking::Spots, 0xb8aea2, Hair::Sweep, 0.45, 0.15, false))
                .wearing(Cut::Smock, 0xd9b45a),
            vec![
                (hm(7.0, 30.0), 40.0, home.chores(&[Look::DryRack, Look::Barrel])),
                (hm(12.0, 0.0), 40.0, vec![fire(world, Town::Saltgrass, 1)]),
                (hm(13.0, 10.0), 40.0, home.chores(&[Look::DryRack])),
                (hm(17.0, 0.0), 60.0, vec![fire(world, Town::Saltgrass, 5)]),
                indoors(hm(20.0, 10.0)),
            ],
        ),
    ]
}
