// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Maro keeps the depot yard in the harbour village.

use super::*;

pub(super) fn resident(world: &World) -> Resident {
    Resident::new(
        "Maro",
        build(Kind::Canine, 2.05, 1.12, 0.4, 0.25, [0xb7793f, 0xf0e2c4, 0x4a3020, 0x5a3a22, 0x2f5d73, 0x3a3d40], Extra::Cap(0xe0a81c))
            .with_face(Features { iris: 0xe0962a, marking: Marking::Mask, mark: 0x7a4a26, hair: Hair::Shag, rest: 0.45, wry: 0.2, fang: true })
            .wearing(Cut::Jumper, 0xe8b13c),
        door_of(world, "Yard House"),
    )
}
