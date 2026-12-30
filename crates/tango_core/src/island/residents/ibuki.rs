// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Ibuki likes the end of Saltgrass Jetty, whatever the weather. There is
//! nothing to do there yet, so for now that is only something to know.

use super::*;

pub(super) fn resident(world: &World) -> Resident {
    Resident::new(
        "Ibuki",
        build(Kind::Bear, 1.95, 1.36, 0.06, 0.45, [0x5b4a3f, 0xcbb89a, 0x2e2622, 0x5b4a3f, 0x8a2f3b, 0x4b5340], Extra::Beanie(0x1f7a78))
            .with_face(Features { iris: 0xc98a3a, marking: Marking::Mask, mark: 0x3a2d26, hair: Hair::Bare, rest: -0.25, wry: 0.2, fang: false })
            .wearing(Cut::Overalls, 0xc9b27a),
        door_of(world, "Hook House"),
        Vec::new(),
    )
    .hardy()
}
