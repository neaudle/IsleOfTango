// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Odde sees to the ropes on the jetty. Pia is his, and in the middle of
//! every game there is.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Limpet House");
    vec![
        home.person(
            "Odde",
            build(Kind::Fish, 2.02, 1.16, 0.6, 0.3, [0x5c6a52, 0xeea566, 0x2e3630, 0x3a2a26, 0x2f5a6a, 0x3a3c40], Extra::Beanie(0xd8a23a))
                .with_face(face(0x58a0b8, Marking::Spots, 0xd8602e, Hair::Shag, 0.4, 0.35, false))
                .wearing(Cut::Jumper, 0xe6e0cc),
        ),
        home.person(
            "Pia",
            build(Kind::Fish, 1.18, 0.92, 0.6, 0.1, [0x748a62, 0xf8bd80, 0x3a4638, 0x7a4a30, 0xd8a23a, 0x3a4a5a], Extra::Scarf(0x2f7a8a))
                .with_face(face(0x58a0b8, Marking::Spots, 0xe8743a, Hair::Sweep, 0.65, 0.1, false))
                .wearing(Cut::Baggy, 0xd8a23a),
        )
        .young(),
    ]
}
