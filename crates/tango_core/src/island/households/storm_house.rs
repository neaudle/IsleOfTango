// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Halla is a ferry skipper with no ferry just now, and keeps an eye on the
//! water in case one turns up.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Storm House");
    vec![home.person(
        "Halla",
        "is a skipper between boats",
        build(Kind::Dragon, 2.0, 1.1, 0.5, 0.35, [0x4d6b5a, 0xd9d6b8, 0x2c3a33, 0x23312b, 0x1f3550, 0x2b2d30], Extra::Cap(0xe9e4d6))
            .with_face(face(0xf0b92e, Marking::Stripes, 0x26382f, Hair::Crest, 0.2, 0.9, true))
            .wearing(Cut::Coat, 0xd9ab3c),
        vec![
            (hm(6.0, 50.0), 60.0, vec![home.step(1.0, Act::Watch)]),
            (hm(9.0, 0.0), 45.0, home.chores(&[Look::Tank, Look::Woodpile])),
            (hm(12.0, 0.0), 90.0, vec![on_jetty(world, 2538.0, 1.0, Act::Watch)]),
            (hm(16.0, 0.0), 60.0, vec![home.step(-1.0, Act::Sip)]),
            indoors(hm(20.0, 0.0)),
        ],
    )]
}
