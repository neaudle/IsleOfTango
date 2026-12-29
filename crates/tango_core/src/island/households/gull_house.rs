// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Iver lends Petra a hand with her boat. She has not asked him to.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::at(world, 2515.8, 2417.7);
    let petra = Home::at(world, 2513.5, 2408.2);
    vec![
        home.person(
            "Iver",
            "would like a go in Petra's boat",
            build(Kind::Dragon, 2.22, 0.94, 0.68, 0.25, [0x7a4a5a, 0xecd8d4, 0x4a2a38, 0x2a1a22, 0x4a6a5a, 0x34343c], Extra::None)
                .with_face(face(0xe0b060, Marking::Mask, 0x5c3644, Hair::Crest, 0.05, 0.35, true))
                .wearing(Cut::Jumper, 0xd8c0a0),
            vec![
                (hm(8.0, 50.0), 50.0, home.chores(&[Look::Dinghy, Look::DryRack])),
                (hm(12.0, 0.0), 60.0, vec![home.step(1.0, "looking across the road")]),
                (hm(14.0, 0.0), 55.0, vec![petra.hand(Look::Dinghy).unwrap_or(petra.call(-1.0, "offering advice")), petra.call(-1.0, "offering advice")]),
                (hm(17.0, 30.0), 60.0, vec![petra.call(-1.0, "still there")]),
                inn(world, hm(20.0, 5.0)),
                indoors(hm(22.0, 15.0)),
            ],
        ),
    ]
}
