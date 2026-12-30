// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Dagny does half the street's washing and hears all of its news. Fen
//! builds things out of what washes up.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Long Yard");
    vec![
        home.person(
            "Dagny",
            build(Kind::Bear, 1.86, 1.16, 0.06, 0.25, [0x3f3836, 0xcdb79c, 0x241f1e, 0x3f3836, 0xc05a6a, 0x46505c], Extra::Scarf(0xf0e2c0))
                .with_face(face(0xd89a40, Marking::Mask, 0xb08f6a, Hair::Shag, 0.4, 0.25, false))
                .wearing(Cut::Smock, 0xf0d9a0),
            vec![
                (hm(11.0, 40.0), 60.0, vec![fire(world, 2)]),
                indoors(hm(13.0, 30.0)),
                (hm(16.0, 50.0), 60.0, vec![fire(world, 3)]),
                indoors(hm(18.0, 10.0)),
            ],
        ),
        home.person(
            "Fen",
            build(Kind::Hare, 2.36, 0.78, 0.3, 0.05, [0x4d4a55, 0xbfb8c4, 0x2a2830, 0xc9d0d8, 0x7f8f3a, 0x33363c], Extra::Beanie(0xb8432f))
                .with_face(face(0xe8c040, Marking::Stripes, 0x2e2b35, Hair::Crest, 0.0, 0.8, false))
                .wearing(Cut::Vest, 0xe0a040),
            vec![
                (hm(10.0, 0.0), 40.0, home.splitting()),
                indoors(hm(10.0, 40.0)),
                (hm(12.0, 10.0), 60.0, vec![fire(world, 4)]),
                (hm(13.0, 40.0), 40.0, home.splitting()),
                indoors(hm(14.0, 20.0)),
                (hm(15.0, 0.0), 45.0, vec![yard(0.55)]),
                (hm(16.0, 0.0), 40.0, home.splitting()),
                indoors(hm(16.0, 40.0)),
                (hm(18.0, 0.0), 60.0, vec![fire(world, 6)]),
                indoors(hm(22.0, 0.0)),
            ],
        ),
    ]
}
