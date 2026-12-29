// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Odde minds the west slip, across the road from the skipper's. Pia is
//! his, and all her friends live over the water.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::at(world, 3537.4, 2495.1);
    let kesi = Home::at(world, 5394.2, 2429.2);
    vec![
        home.person(
            "Odde",
            "minds the west slip",
            build(Kind::Canine, 2.02, 1.16, 0.55, 0.3, [0x8c5a3c, 0xf0dcc0, 0x3c2a22, 0x54382a, 0x2f5a6a, 0x3a3c40], Extra::Beanie(0xd8a23a))
                .with_face(face(0x58a0b8, Marking::Blaze, 0xf0dcc0, Hair::Shag, 0.4, 0.35, false))
                .wearing(Cut::Jumper, 0xe6e0cc),
            vec![
                (hm(8.0, 20.0), 60.0, vec![slip(false, 2, "seeing Pia off")]),
                (hm(9.0, 0.0), 60.0, vec![slip(false, 0, "seeing to the letters")]),
                (hm(10.0, 10.0), 45.0, home.chores(&[Look::Woodpile, Look::Barrel])),
                (hm(12.0, 45.0), 90.0, vec![slip(false, 0, "looking out for the boat")]),
                (hm(14.0, 15.0), 45.0, home.chores(&[Look::Barrel, Look::Woodpile])),
                (hm(16.0, 45.0), 60.0, vec![slip(false, 0, "looking out for the boat")]),
                // Over on the last boat but one, and back with her on the last.
                (hm(17.0, 25.0), 200.0, vec![slip(true, 0, "come over to fetch Pia home")]),
                indoors(hm(19.0, 35.0)),
            ],
        ),
        home.person(
            "Pia",
            "is eight, and has friends over the water",
            build(Kind::Canine, 1.18, 0.92, 0.6, 0.1, [0xc07a4c, 0xfaeedc, 0x4c3226, 0x7a4a30, 0xd8a23a, 0x3a4a5a], Extra::Scarf(0x2f7a8a))
                .with_face(face(0x58a0b8, Marking::Blaze, 0xfaeedc, Hair::Sweep, 0.65, 0.1, false))
                .wearing(Cut::Baggy, 0xd8a23a),
            vec![
                // It is a long way up from the far slip on short legs, and
                // longer coming back.
                (hm(8.0, 20.0), 40.0, vec![knot(5424.0, 2424.0, 3, "racing Rafi"), kesi.call(1.0, "come over to see Kesi")]),
                (hm(13.0, 10.0), 150.0, vec![football(world, Town::Ramsfold, 1)]),
                (hm(15.0, 30.0), 40.0, vec![kesi.call(1.0, "come over to see Kesi"), knot(5424.0, 2424.0, 3, "racing Rafi")]),
                indoors(hm(17.0, 0.0)),
            ],
        )
        .young(),
    ]
}
