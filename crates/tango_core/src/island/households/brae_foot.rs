// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Hedda's is the first house you come to up the brae, and she knows it.
//! Rafi is hers, and Kesi's best friend.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Brae Foot");
    vec![
        home.person(
            "Hedda",
            build(Kind::Bear, 1.82, 1.28, 0.06, 0.3, [0xdcb48c, 0xfaeedc, 0x8a6444, 0x7a4a30, 0x3a6a5a, 0x46403c], Extra::Scarf(0xe06a4a))
                .with_face(face(0x6a5030, Marking::Blaze, 0xfaeedc, Hair::Shag, 0.5, 0.3, false))
                .wearing(Cut::Jumper, 0xf0d8a8),
        ),
        home.person(
            "Rafi",
            build(Kind::Bear, 1.22, 0.88, 0.08, 0.0, [0xc89a70, 0xf6e8d4, 0x745238, 0x4a2c1e, 0x4a8ac0, 0x40464e], Extra::None)
                .with_face(face(0x6a5030, Marking::Mask, 0x96704e, Hair::Shag, 0.65, 0.1, false))
                .wearing(Cut::Baggy, 0xf4f0e0),
        )
        .young(),
    ]
}
