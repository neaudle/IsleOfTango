// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Sanna has read a book about hot baths somewhere else, and keeps a towel
//! for everybody in case it catches on.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Swift House");
    vec![home.person(
        "Sanna",
        "keeps a towel for everybody",
        build(Kind::Canine, 1.88, 1.12, 0.72, 0.3, [0xf4f3ee, 0xffffff, 0xb9c0c6, 0xe4e6e4, 0x35568a, 0x2f3a4c], Extra::Scarf(0xd9553f))
            .with_face(face(0x4aa3c4, Marking::Plain, 0xd5dade, Hair::Shag, 0.6, 0.1, false))
            .wearing(Cut::Coat, 0xf0e6cc),
        vec![
            (hm(8.0, 0.0), 50.0, home.chores(&[Look::Line, Look::Barrel])),
            (hm(12.0, 0.0), 60.0, vec![home.step(1.0, Act::Listen)]),
            (hm(14.0, 0.0), 50.0, home.chores(&[Look::Line, Look::Tank])),
            (hm(17.0, 0.0), 60.0, vec![home.step(-1.0, Act::Sip)]),
            indoors(hm(21.0, 0.0)),
        ],
    )]
}
