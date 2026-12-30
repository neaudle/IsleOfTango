// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Yrsa is nine and lives along the Bay Road. She cannot leave a rover alone (see `people::young`).

use super::*;

pub(super) fn resident(world: &World) -> Resident {
    Resident::new(
        "Yrsa",
        build(Kind::Dragon, 1.24, 0.86, 0.62, 0.0, [0xcdb898, 0xf4ecd9, 0x5a4a3c, 0x3f6f6a, 0xd2452f, 0x30384a], Extra::None)
            .with_face(Features { iris: 0x4fc07a, marking: Marking::Spots, mark: 0x9a7650, hair: Hair::Shag, rest: 0.6, wry: 0.0, fang: true })
            .wearing(Cut::Baggy, 0xf4d35e),
        door_of(world, "Bench House"),
    )
    .young()
}
