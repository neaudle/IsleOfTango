// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Vigdis kept a light once, and still gets up to look at the weather.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Tern House");
    vec![home.person(
        "Vigdis",
        "watches the weather come in",
        build(Kind::Hare, 2.22, 0.94, 0.5, 0.35, [0x6f6a66, 0xe9e3d8, 0x35312f, 0xd9d4c8, 0x27485c, 0x2b2d30], Extra::Beanie(0xc8402f))
            .with_face(face(0xd9a030, Marking::Blaze, 0xe9e3d8, Hair::Bare, 0.25, 0.3, false))
            .wearing(Cut::Coat, 0xe0a81c),
        vec![
            (hm(6.0, 40.0), 60.0, vec![home.step(1.0, Act::Watch)]),
            (hm(9.0, 0.0), 35.0, home.chores(&[Look::Tank, Look::Woodpile])),
            indoors(hm(12.0, 0.0)),
            (hm(12.0, 50.0), 60.0, vec![home.step(-1.0, Act::Sip)]),
            (hm(15.0, 0.0), 35.0, home.chores(&[Look::Barrel, Look::Tank])),
            indoors(hm(22.0, 40.0)),
        ],
    )]
}
