// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Signe and Bo have been married so long they finish each other's chores.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Window House");
    vec![
        home.person(
            "Signe",
            build(Kind::Canine, 1.8, 1.24, 0.56, 0.45, [0xd0a878, 0xfaf0dc, 0x7a5a3a, 0x9a6a4a, 0x6a7a3a, 0x4a4440], Extra::Beanie(0xd8a03a))
                .with_face(face(0x8a6a30, Marking::Spots, 0xb08a5c, Hair::Shag, 0.45, 0.1, false))
                .wearing(Cut::Smock, 0xf0e4c0),
            Vec::new(),
        ),
        home.person(
            "Bo",
            build(Kind::Canine, 2.26, 1.2, 0.5, 0.65, [0x6a7078, 0xdfe2e4, 0x3a3e44, 0x4a4e54, 0x9a4a3a, 0x3a3f3a], Extra::None)
                .with_face(face(0xc0c8a0, Marking::Blaze, 0xdfe2e4, Hair::Bare, 0.15, 0.15, false))
                .wearing(Cut::Overalls, 0xdfe2e4),
            Vec::new(),
        ),
    ]
}
