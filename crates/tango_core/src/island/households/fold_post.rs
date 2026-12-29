// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Mattis goes over on the first boat for the letters, and is home with them
//! before they are cold.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::at(world, 5357.7, 2442.7);
    let elke = Home::at(world, 5352.0, 2428.8);
    vec![
        home.person(
            "Mattis",
            "takes the letters round Ramsfold",
            build(Kind::Canine, 1.92, 0.98, 0.6, 0.15, [0xa8a49c, 0xf4f2ec, 0x55524c, 0x36342f, 0xb84a34, 0x34404c], Extra::Cap(0xb84a34))
                .with_face(face(0xe0a030, Marking::Mask, 0x6c6962, Hair::Crest, 0.5, 0.2, true))
                .wearing(Cut::Coat, 0xf0d890),
            vec![
                // Over on the 08.00 and up to Saltgrass on the truck, to
                // change bags with Linnea; back on the next and the 14.00.
                (hm(6.0, 0.0), 500.0, vec![knot(2603.0, 2390.5, 1, "changing letter bags with Linnea")]),
                (hm(11.0, 33.0), 20.0, vec![
                    Home::at(world, 5330.4, 2429.5).call(0.0, "bringing round the letters"),
                    Home::at(world, 5352.0, 2428.8).call(0.0, "bringing round the letters"),
                    Home::at(world, 5375.4, 2435.8).call(1.0, "bringing round the letters"),
                    Home::at(world, 5394.2, 2429.2).call(-1.0, "bringing round the letters"),
                    Home::at(world, 5443.7, 2388.0).call(0.0, "leaving Sorrel's under a stone"),
                    Home::at(world, 5465.3, 2390.4).call(0.0, "bringing round the letters"),
                    Home::at(world, 5484.5, 2383.6).call(0.0, "bringing round the letters"),
                    Home::at(world, 5509.5, 2388.8).call(0.0, "bringing round the letters"),
                ]),
                (hm(19.0, 5.0), 70.0, vec![elke.call(-1.0, "telling her who got what")]),
                indoors(hm(20.0, 20.0)),
            ],
        ),
    ]
}
