// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Odde sees to the ropes on the jetty. Pia is his, and in the middle of
//! every game there is.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Limpet House");
    let kesi = Home::named(world, "Bramble House");
    vec![
        home.person(
            "Odde",
            "sees to the ropes on the jetty",
            build(Kind::Canine, 2.02, 1.16, 0.55, 0.3, [0x8c5a3c, 0xf0dcc0, 0x3c2a22, 0x54382a, 0x2f5a6a, 0x3a3c40], Extra::Beanie(0xd8a23a))
                .with_face(face(0x58a0b8, Marking::Blaze, 0xf0dcc0, Hair::Shag, 0.4, 0.35, false))
                .wearing(Cut::Jumper, 0xe6e0cc),
            vec![
                (hm(8.0, 20.0), 60.0, vec![home.step(1.0, Act::Watch)]),
                (hm(10.0, 10.0), 45.0, home.chores(&[Look::Woodpile, Look::Barrel])),
                (hm(12.0, 45.0), 90.0, vec![on_jetty(world, 2524.0, -1.0, Act::Sort)]),
                (hm(15.0, 30.0), 45.0, home.chores(&[Look::Barrel, Look::Woodpile])),
                (hm(17.0, 30.0), 60.0, vec![home.step(1.0, Act::Sip)]),
                indoors(hm(19.0, 35.0)),
            ],
        ),
        home.person(
            "Pia",
            "is eight, and wants the ball",
            build(Kind::Canine, 1.18, 0.92, 0.6, 0.1, [0xc07a4c, 0xfaeedc, 0x4c3226, 0x7a4a30, 0xd8a23a, 0x3a4a5a], Extra::Scarf(0x2f7a8a))
                .with_face(face(0x58a0b8, Marking::Blaze, 0xfaeedc, Hair::Sweep, 0.65, 0.1, false))
                .wearing(Cut::Baggy, 0xd8a23a),
            vec![
                (hm(10.0, 0.0), 40.0, vec![kesi.call(0.0, Act::Stand)]),
                (hm(14.0, 50.0), 130.0, vec![football(world, 1)]),
                (hm(17.0, 0.0), 60.0, vec![kesi.call(0.0, Act::Tinker)]),
                indoors(hm(18.0, 45.0)),
            ],
        )
        .young(),
    ]
}
