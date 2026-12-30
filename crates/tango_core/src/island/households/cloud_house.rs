// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Mattis takes the letters along Loft Row, and is home before they are
//! cold.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Cloud House");
    let elke = Home::named(world, "Blue Door");
    vec![
        home.person(
            "Mattis",
            build(Kind::Canine, 1.92, 0.98, 0.6, 0.15, [0xa8a49c, 0xf4f2ec, 0x55524c, 0x36342f, 0xb84a34, 0x34404c], Extra::Cap(0xb84a34))
                .with_face(face(0xe0a030, Marking::Mask, 0x6c6962, Hair::Crest, 0.5, 0.2, true))
                .wearing(Cut::Coat, 0xf0d890),
            vec![
                (hm(19.0, 5.0), 70.0, vec![elke.call(-1.0, Act::Stand)]),
                indoors(hm(20.0, 20.0)),
            ],
        ),
    ]
}
