// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Orla looks after the village's oil tanks and stoves. Birger, her
//! husband, cooks, and is out for a breath of air whenever something is in
//! the oven.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Red Steps");
    let over_the_way = Home::named(world, "Bay Corner");
    vec![
        home.person(
            "Orla",
            "keeps the village's stoves lit",
            build(Kind::Hare, 1.92, 1.12, 0.3, 0.2, [0x7a5a44, 0xe9d8c2, 0x4a3426, 0x5c3a28, 0x35505f, 0x3f3b34], Extra::Cap(0x8a3f34))
                .with_face(face(0x9a7a3a, Marking::Plain, 0x5f4433, Hair::Shag, 0.1, 0.6, false))
                .wearing(Cut::Overalls, 0xc9b48a),
            vec![
                (hm(8.0, 0.0), 40.0, home.chores(&[Look::Tank, Look::Woodpile])),
                (hm(11.0, 0.0), 45.0, vec![over_the_way.step(1.0, "seeing how Hesper's stove draws")]),
                (hm(12.0, 10.0), 45.0, vec![home.step(1.0, "wiping the soot off her hands")]),
                (hm(13.0, 20.0), 40.0, home.chores(&[Look::Woodpile, Look::Tank])),
                (hm(17.0, 50.0), 60.0, vec![fire(world, Town::Saltgrass, 2)]),
                inn(world, hm(20.0, 38.0)),
                indoors(hm(22.0, 20.0)),
            ],
        ),
        home.person(
            "Birger",
            "cooks for whoever is hungry",
            build(Kind::Bear, 2.16, 1.44, 0.06, 0.5, [0xd9c7a8, 0xf3ead8, 0x8a7458, 0xd9c7a8, 0x4f6b4a, 0x4a4238], Extra::Apron(0xf0e9da))
                .with_face(face(0x5a86b8, Marking::Blaze, 0xf3ead8, Hair::Bare, 0.55, 0.0, false))
                .wearing(Cut::Jumper, 0xe9dfc8),
            vec![
                (hm(9.0, 30.0), 40.0, vec![home.step(-1.0, "out for a breath of air")]),
                (hm(12.0, 15.0), 45.0, vec![fire(world, Town::Saltgrass, 6)]),
                (hm(13.0, 30.0), 40.0, vec![home.step(-1.0, "letting the kitchen cool")]),
                indoors(hm(15.0, 0.0)),
                (hm(18.0, 20.0), 60.0, vec![fire(world, Town::Saltgrass, 3)]),
                inn(world, hm(20.0, 34.0)),
                indoors(hm(22.0, 25.0)),
            ],
        ),
    ]
}
