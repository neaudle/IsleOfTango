// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Iver lends Petra a hand with her boat. She has not asked him to.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Gull House");
    let petra = Home::named(world, "Boat House");
    vec![
        home.person(
            "Iver",
            "would like a go in Petra's boat",
            build(Kind::Dragon, 2.22, 0.94, 0.68, 0.25, [0x7a4a5a, 0xecd8d4, 0x4a2a38, 0x2a1a22, 0x4a6a5a, 0x34343c], Extra::None)
                .with_face(face(0xe0b060, Marking::Mask, 0x5c3644, Hair::Crest, 0.05, 0.35, true))
                .wearing(Cut::Jumper, 0xd8c0a0),
            vec![
                (hm(6.0, 40.0), 500.0, vec![on_jetty(world, 2551.0, 1.0, Act::Fish, "fishing off the jetty, for want of a boat")]),
                (hm(13.0, 25.0), 55.0, vec![petra.hand(Look::Dinghy).unwrap_or(petra.call(-1.0, "offering advice")), petra.call(-1.0, "offering advice")]),
                (hm(17.0, 30.0), 60.0, vec![petra.call(-1.0, "still there")]),
                inn(world, hm(20.0, 5.0)),
                indoors(hm(22.0, 15.0)),
            ],
        ),
    ]
}
