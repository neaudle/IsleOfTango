// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Alma and Ketil have the stove going by six, all year round.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Stove House");
    let petra = Home::named(world, "Boat House");
    let signe = Home::named(world, "Window House");
    vec![
        home.person(
            "Alma",
            build(Kind::Hare, 1.74, 1.1, 0.3, 0.65, [0xdcd6cc, 0xfbf9f4, 0x8c867c, 0xdcd6cc, 0x5a3a6a, 0x44424a], Extra::Scarf(0xc89a4a))
                .with_face(face(0x90a0c0, Marking::Plain, 0xbcb6ac, Hair::Long, 0.3, 0.45, false))
                .wearing(Cut::Coat, 0xc89a4a),
            vec![
                (hm(12.0, 30.0), 60.0, vec![home.step(1.0, Act::Watch)]),
                (hm(16.0, 40.0), 70.0, vec![signe.call(-1.0, Act::Stand)]),
                indoors(hm(19.0, 10.0)),
            ],
        ),
        home.person(
            "Ketil",
            build(Kind::Bear, 2.1, 1.4, 0.06, 0.4, [0xa08a70, 0xe6dac8, 0x64543f, 0xa08a70, 0x6a3a34, 0x3a4044], Extra::None)
                .with_face(face(0x5a8a50, Marking::Stripes, 0x7c6850, Hair::Shag, 0.5, 0.0, true))
                .wearing(Cut::Vest, 0xd0a060),
            vec![
                (hm(7.0, 30.0), 50.0, home.splitting()),
                indoors(hm(8.0, 20.0)),
                (hm(10.0, 40.0), 50.0, vec![petra.call(0.0, Act::Stand)]),
                (hm(13.0, 0.0), 50.0, home.splitting()),
                indoors(hm(13.0, 50.0)),
            ],
        ),
    ]
}
