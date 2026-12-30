// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Signe and Bo have been married so long they finish each other's chores.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Window House");
    let corner = Home::named(world, "Long Yard");
    vec![
        home.person(
            "Signe",
            "grows leeks behind the oil tank",
            build(Kind::Canine, 1.8, 1.24, 0.56, 0.45, [0xd0a878, 0xfaf0dc, 0x7a5a3a, 0x9a6a4a, 0x6a7a3a, 0x4a4440], Extra::Beanie(0xd8a03a))
                .with_face(face(0x8a6a30, Marking::Spots, 0xb08a5c, Hair::Shag, 0.45, 0.1, false))
                .wearing(Cut::Smock, 0xf0e4c0),
            vec![
                (hm(8.0, 0.0), 45.0, home.chores(&[Look::Tank, Look::Line])),
                (hm(11.0, 30.0), 60.0, vec![home.step(1.0, "telling Bo what is next")]),
                (hm(13.0, 30.0), 45.0, home.chores(&[Look::Line, Look::Tank])),
                bath(world, hm(15.0, 10.0), 3),
                (hm(17.0, 20.0), 60.0, vec![corner.call(1.0, "passing the evening")]),
                indoors(hm(20.0, 10.0)),
            ],
        ),
        home.person(
            "Bo",
            "does what is next",
            build(Kind::Canine, 2.26, 1.2, 0.5, 0.65, [0x6a7078, 0xdfe2e4, 0x3a3e44, 0x4a4e54, 0x9a4a3a, 0x3a3f3a], Extra::None)
                .with_face(face(0xc0c8a0, Marking::Blaze, 0xdfe2e4, Hair::Bare, 0.15, 0.15, false))
                .wearing(Cut::Overalls, 0xdfe2e4),
            vec![
                (hm(8.0, 0.0), 45.0, vec![home.chore(Look::Woodpile), home.hand(Look::Line)].into_iter().flatten().collect()),
                (hm(11.0, 30.0), 60.0, vec![home.step(-1.0, "hearing what is next")]),
                (hm(13.0, 30.0), 45.0, vec![home.hand(Look::Line), home.chore(Look::Woodpile)].into_iter().flatten().collect()),
                bath(world, hm(15.0, 14.0), 4),
                (hm(17.0, 20.0), 60.0, vec![corner.call(0.0, "passing the evening")]),
                indoors(hm(20.0, 20.0)),
            ],
        ),
    ]
}
