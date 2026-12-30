// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Torgny will saw up anything anybody brings him.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Cork House");
    vec![home.person(
        "Torgny",
        "saws whatever you bring him",
        build(Kind::Dragon, 2.36, 1.34, 0.8, 0.45, [0x4f6a4a, 0xd8d8b0, 0x2c3a2a, 0x2a2f26, 0xb0482e, 0x4a4034], Extra::Beanie(0xd9a441))
            .with_face(face(0xe0b040, Marking::Stripes, 0x33472f, Hair::Crest, 0.15, 0.3, true))
            .wearing(Cut::Overalls, 0xd8c8a0),
        vec![
            (hm(8.0, 0.0), 60.0, home.chores(&[Look::Woodpile, Look::Tank])),
            indoors(hm(12.0, 20.0)),
            (hm(13.0, 30.0), 60.0, home.chores(&[Look::Woodpile, Look::Barrel])),
            (hm(16.0, 30.0), 60.0, vec![home.step(1.0, Act::Sip)]),
            indoors(hm(18.0, 0.0)),
        ],
    )]
}
