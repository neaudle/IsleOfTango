// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Una saws with Torgny along the road. Rolf did it before her, and comes out
//! to see that she is doing it right.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Slate House");
    vec![
        home.person(
            "Una",
            build(Kind::Canine, 2.18, 1.2, 0.62, 0.25, [0xb5562f, 0xf6e6d0, 0x3a2620, 0x7a2f1e, 0x3f7a78, 0x4a4238], Extra::Scarf(0xe8c23a))
                .with_face(face(0x58b070, Marking::Blaze, 0xf6e6d0, Hair::Sweep, 0.35, 0.45, true))
                .wearing(Cut::Vest, 0xe8dcc0),
            Vec::new(),
        ),
        home.person(
            "Rolf",
            build(Kind::Bear, 1.98, 1.36, 0.05, 0.6, [0x8d8a86, 0xe4e0d8, 0x55524e, 0xb8b4ae, 0x5a4a6a, 0x3c3a3a], Extra::Cap(0x5f4a34))
                .with_face(face(0x7aa0c0, Marking::Mask, 0x625f5c, Hair::Shag, 0.2, 0.5, false))
                .wearing(Cut::Jumper, 0xc8b890),
            Vec::new(),
        ),
    ]
}
