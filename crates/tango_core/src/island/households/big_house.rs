// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Greta has the big house across from the depot. She has heard all the stories
//! before, and laughs in the right place every time.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::at(world, 2594.4, 2405.0);
    vec![home.person(
        "Greta",
        build(Kind::Bear, 2.12, 1.22, 0.05, 0.3, [0x8a5a3a, 0xf0dcc0, 0x4a2c1c, 0xc8c0b4, 0x8c3a2d, 0x3a3f46], Extra::Apron(0xe9e4d6))
            .with_face(face(0x5a8f5a, Marking::Blaze, 0xf0dcc0, Hair::Long, 0.5, 0.35, false))
            .wearing(Cut::Jumper, 0xe0b04a),
    )]
}
