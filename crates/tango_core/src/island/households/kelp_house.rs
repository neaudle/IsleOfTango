// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Kaede grows salad under lamps in the back room, the whole year round.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Kelp House");
    vec![home.person(
        "Kaede",
        "grows greens under lamps",
        build(Kind::Hare, 2.15, 0.9, 0.4, 0.3, [0x8a6f5c, 0xf0e6d6, 0x4c3b30, 0x3b2a22, 0x7a4f8a, 0x4b5340], Extra::Beanie(0xc7d36a))
            .with_face(face(0x9a6fd0, Marking::Blaze, 0xf0e6d6, Hair::Long, 0.3, 0.0, false))
            .wearing(Cut::Smock, 0xe8c84a),
        vec![
            (hm(7.0, 0.0), 45.0, home.chores(&[Look::Barrel, Look::Tank])),
            (hm(10.0, 30.0), 60.0, vec![home.step(1.0, Act::Sort)]),
            (hm(13.0, 0.0), 45.0, home.chores(&[Look::Tank, Look::Barrel])),
            (hm(16.0, 0.0), 60.0, vec![home.step(-1.0, Act::Watch)]),
            indoors(hm(20.0, 0.0)),
        ],
    )]
}
