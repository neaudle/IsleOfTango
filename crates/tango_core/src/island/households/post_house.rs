// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Linnea carries the letters round, on foot, and is late because
//! everybody wants a word.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::at(world, 2687.2, 2431.0);
    vec![
        home.person(
            "Linnea",
            "takes the letters round Saltgrass",
            build(Kind::Hare, 2.02, 0.92, 0.3, 0.2, [0xc8bcae, 0xf8f2ea, 0x74685c, 0x8a4a3a, 0x2f5f8a, 0x30343c], Extra::Cap(0x2f5f8a))
                .with_face(face(0x7a5ac0, Marking::Blaze, 0xf8f2ea, Hair::Sweep, 0.4, 0.1, false))
                .wearing(Cut::Coat, 0xe8c860),
            vec![
                (hm(8.0, 25.0), 24.0, vec![
                    Home::at(world, 2650.2, 2423.4).call(1.0, "seeing if there is anything for Tove"),
                    Home::at(world, 2674.0, 2402.5).call(0.0, "bringing Aud a letter"),
                    Home::at(world, 2713.1, 2412.7).call(0.0, "bringing round the letters"),
                    Home::at(world, 2723.8, 2442.4).call(0.0, "bringing round the letters"),
                    Home::at(world, 2747.5, 2435.5).call(0.0, "bringing round the letters"),
                    Home::at(world, 2769.8, 2434.5).call(0.0, "reading Gorm his letter"),
                ]),
                // The Ramsfold bag comes in on the truck.
                (hm(10.0, 45.0), 130.0, vec![knot(2603.0, 2390.5, 3, "changing letter bags with Mattis")]),
                (hm(13.0, 0.0), 24.0, vec![
                    Home::at(world, 2612.8, 2420.0).call(0.0, "bringing round the letters"),
                    Home::at(world, 2574.2, 2406.4).call(0.0, "bringing round the letters"),
                    Home::at(world, 2554.3, 2409.2).call(1.0, "swapping news with Dagny"),
                    Home::at(world, 2538.3, 2427.5).call(0.0, "bringing round the letters"),
                    Home::at(world, 2513.5, 2408.2).call(0.0, "bringing round the letters"),
                    Home::at(world, 2497.1, 2423.3).call(0.0, "bringing round the letters"),
                ]),
                indoors(hm(15.0, 30.0)),
                (hm(17.0, 20.0), 70.0, vec![home.step(1.0, "resting her feet")]),
                indoors(hm(19.0, 40.0)),
            ],
        ),
    ]
}
