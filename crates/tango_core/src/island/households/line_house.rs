// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Marit has more washing than line. Most of it is Pim's.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Line House");
    vec![
        home.person(
            "Marit",
            build(Kind::Canine, 1.98, 1.12, 0.52, 0.3, [0x5a4a42, 0xdccab4, 0x34291f, 0x7a3a2a, 0x5f8a5a, 0x3a3f48], Extra::Apron(0xc8a878))
                .with_face(face(0x7ac070, Marking::Blaze, 0xdccab4, Hair::Shag, 0.35, 0.2, false))
                .wearing(Cut::Overalls, 0xe0d0a0),
        ),
        home.person(
            "Pim",
            build(Kind::Canine, 1.3, 0.9, 0.6, 0.0, [0x7a665a, 0xecdcc8, 0x453830, 0x9a4a34, 0xd8b03a, 0x3f5a6a], Extra::Beanie(0xc84a3a))
                .with_face(face(0x7ac070, Marking::Blaze, 0xecdcc8, Hair::Shag, 0.6, 0.4, true))
                .wearing(Cut::Baggy, 0xf0ead8),
        )
        .young(),
    ]
}
