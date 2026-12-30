// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Solveig moved up the hill for some peace, and bakes for whoever climbs up
//! after her.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Ptarmigan House");
    vec![
        home.person(
            "Solveig",
            build(Kind::Canine, 2.12, 1.32, 0.5, 0.4, [0xf0e4d0, 0xfdf9f0, 0xa89878, 0xc8a060, 0x4a6a8a, 0x44484c], Extra::Apron(0xf4f0e4))
                .with_face(face(0x5a9ac0, Marking::Plain, 0xd0c4ac, Hair::Sweep, 0.35, 0.35, false))
                .wearing(Cut::Jumper, 0xf4f0e4),
            Vec::new(),
        ),
    ]
}
