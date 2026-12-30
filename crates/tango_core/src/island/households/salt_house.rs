// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Milla bakes, and the whole of the Bay Road can tell.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Salt House");
    vec![home.person(
        "Milla",
        "bakes for the Bay Road",
        build(Kind::Bear, 1.94, 1.28, 0.06, 0.4, [0xe9dcc4, 0xfbf6ea, 0xb39b78, 0xc06a3c, 0x7a9ab0, 0x4a4640], Extra::Apron(0xf4f0e4))
            .with_face(face(0x6a8a3a, Marking::Spots, 0xcdb48c, Hair::Long, 0.55, 0.15, false))
            .wearing(Cut::Jumper, 0xe08a5a),
        vec![
            (hm(7.0, 0.0), 60.0, vec![home.step(1.0, Act::Sweep)]),
            (hm(9.0, 30.0), 60.0, vec![home.step(-1.0, Act::Sip)]),
            indoors(hm(12.0, 30.0)),
            (hm(13.0, 30.0), 60.0, vec![home.step(1.0, Act::Sweep)]),
            (hm(16.0, 30.0), 60.0, vec![home.step(-1.0, Act::Sip)]),
            indoors(hm(19.0, 0.0)),
        ],
    )]
}
