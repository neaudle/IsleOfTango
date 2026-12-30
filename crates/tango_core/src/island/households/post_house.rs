// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Linnea carries the letters round, on foot, and is late because
//! everybody wants a word.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Post House");
    vec![
        home.person(
            "Linnea",
            "takes the letters round Saltgrass",
            build(Kind::Hare, 2.02, 0.92, 0.3, 0.2, [0xc8bcae, 0xf8f2ea, 0x74685c, 0x8a4a3a, 0x2f5f8a, 0x30343c], Extra::Cap(0x2f5f8a))
                .with_face(face(0x7a5ac0, Marking::Blaze, 0xf8f2ea, Hair::Sweep, 0.4, 0.1, false))
                .wearing(Cut::Coat, 0xe8c860),
            vec![
                (hm(8.0, 25.0), 24.0, vec![
                    // Down the brae and along the Quay.
                    Home::named(world, "Last House").call(0.0, "reading Gorm his letter"),
                    Home::named(world, "Skiff House").call(1.0, "seeing if there is anything for Tove"),
                    Home::named(world, "Washing House").call(0.0, "bringing round the letters"),
                    Home::named(world, "Line House").call(0.0, "bringing round the letters"),
                ]),
                // The Ramsfold bag comes in on the truck.
                (hm(10.0, 45.0), 130.0, vec![knot(2603.0, 2390.5, 3, "changing letter bags with Mattis")]),
                (hm(13.0, 0.0), 24.0, vec![
                    // Up the steps, and back along the Bay Road.
                    Home::named(world, "Rope House").call(0.0, "bringing Aud a letter"),
                    Home::named(world, "Long Yard").call(1.0, "swapping news with Dagny"),
                    Home::named(world, "Bench House").call(0.0, "bringing round the letters"),
                ]),
                indoors(hm(15.0, 30.0)),
                (hm(17.0, 20.0), 70.0, vec![home.step(1.0, "resting her feet")]),
                indoors(hm(19.0, 40.0)),
            ],
        ),
    ]
}
