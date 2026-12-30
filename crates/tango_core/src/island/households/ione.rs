// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Ione keeps the island's tide and weather book, and is out looking at
//! both most of the day.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Glass House");
    vec![home.person(
        "Ione",
        "keeps the tide and weather book",
        build(Kind::Dragon, 2.4, 1.02, 0.72, 0.5, [0xd8d2c4, 0xf6f2e8, 0x7a7468, 0x4a6a6a, 0x27404f, 0x2f3238], Extra::None)
            .with_face(face(0x5ab0a0, Marking::Plain, 0xb0a898, Hair::Sweep, -0.15, 0.2, false))
            .wearing(Cut::Coat, 0xb8c4c0),
        vec![
            (hm(7.0, 0.0), 40.0, vec![(jetty(2642.0, 2556.0), "reading the tide")]),
            (hm(9.0, 0.0), 45.0, vec![home.step(-1.0, "writing up the weather")]),
            (hm(12.0, 0.0), 60.0, vec![fire(world, Town::Saltgrass, 3)]),
            (hm(13.0, 10.0), 45.0, vec![home.step(-1.0, "writing up the weather")]),
            (hm(15.0, 20.0), 50.0, vec![(jetty(2642.0, 2556.0), "reading the tide")]),
            indoors(hm(18.0, 30.0)),
        ],
    )]
}
