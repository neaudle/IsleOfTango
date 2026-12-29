// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Birk and Nanna have the last house before the pass, and wash for most of
//! the others, theirs being the one line that gets any wind.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::at(world, 1803.3, 1994.8);
    vec![
        home.person(
            "Nanna",
            "has the only washing line with a wind",
            build(Kind::Dragon, 1.98, 1.14, 0.7, 0.35, [0xc87a6a, 0xf8e4d4, 0x8a4a42, 0x5a2a2a, 0x4f8a9a, 0x4a4a4e], Extra::Apron(0xe8e4d8))
                .with_face(face(0x60a0a8, Marking::Plain, 0xa85e52, Hair::Sweep, 0.5, 0.2, false))
                .wearing(Cut::Jumper, 0xf0e0b0),
            vec![
                (hm(8.0, 10.0), 50.0, home.chores(&[Look::Line, Look::Tank])),
                (hm(11.0, 40.0), 60.0, vec![home.step(1.0, "seeing who is on the road")]),
                (hm(14.0, 0.0), 50.0, home.chores(&[Look::Line, Look::Woodpile])),
                (hm(17.0, 30.0), 60.0, vec![home.step(1.0, "waiting for the last of it to dry")]),
                indoors(hm(20.0, 10.0)),
            ],
        ),
        home.person(
            "Birk",
            "carries the washing up and down",
            build(Kind::Canine, 2.1, 1.04, 0.55, 0.5, [0xe0c890, 0xfaf4e0, 0xa88a50, 0xc8a860, 0x5a7a4a, 0x46423a], Extra::Cap(0x3a5a4a))
                .with_face(face(0x70604a, Marking::Spots, 0xb89a60, Hair::Bare, 0.3, 0.25, false))
                .wearing(Cut::Vest, 0xd06a3a),
            vec![
                (hm(9.0, 30.0), 50.0, vec![home.hand(Look::Line).unwrap_or(home.step(-1.0, "holding the pegs"))]),
                (hm(11.0, 40.0), 60.0, vec![home.step(-1.0, "getting his breath back")]),
                (hm(15.0, 0.0), 50.0, home.chores(&[Look::Tank])),
                (hm(17.0, 30.0), 60.0, vec![home.step(-1.0, "getting his breath back again")]),
                indoors(hm(20.0, 10.0)),
            ],
        ),
    ]
}
