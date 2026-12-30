// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Torvi and Ailo own one dinghy between them and scrape a side each.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Dinghy House");
    vec![
        home.person(
            "Torvi",
            "owns the port half of a dinghy",
            build(Kind::Dragon, 2.34, 1.08, 0.74, 0.45, [0xc0b090, 0xf4ecd8, 0x7a6a4e, 0x5a3a2a, 0x2f6a6a, 0x34383a], Extra::None)
                .with_face(face(0x50c0b0, Marking::Mask, 0x94845f, Hair::Long, 0.1, 0.6, false))
                .wearing(Cut::Vest, 0xe0a850),
            vec![
                (hm(8.0, 40.0), 50.0, home.chores(&[Look::Dinghy, Look::Woodpile])),
                (hm(12.0, 20.0), 60.0, vec![home.step(1.0, "arguing about paint")]),
                (hm(14.0, 0.0), 50.0, home.chores(&[Look::Dinghy, Look::Woodpile])),
                stall(world, "Torvi",hm(16.0, 20.0)),
                (hm(17.0, 30.0), 70.0, vec![home.step(1.0, "having the neighbours over")]),
                inn(world, hm(20.0, 8.0)),
                indoors(hm(22.0, 0.0)),
            ],
        ),
        home.person(
            "Ailo",
            "owns the starboard half of a dinghy",
            build(Kind::Bear, 2.08, 1.36, 0.05, 0.35, [0x3c4048, 0xb8bcc0, 0x24262c, 0x3c4048, 0xc87a3a, 0x3f4238], Extra::Beanie(0xe8e0c8))
                .with_face(face(0xd0a040, Marking::Plain, 0x2c3036, Hair::Bare, 0.45, 0.0, false))
                .wearing(Cut::Jumper, 0xe8e0c8),
            vec![
                (hm(8.0, 40.0), 50.0, vec![home.hand(Look::Dinghy).unwrap_or(home.step(-1.0, "waiting for a turn")), home.step(-1.0, "waiting for the kettle")]),
                (hm(12.0, 20.0), 60.0, vec![home.step(-1.0, "arguing about paint")]),
                (hm(14.0, 0.0), 50.0, vec![home.hand(Look::Dinghy).unwrap_or(home.step(-1.0, "waiting for a turn")), home.step(-1.0, "waiting for the kettle")]),
                (hm(17.0, 30.0), 70.0, vec![home.step(-1.0, "having the neighbours over")]),
                indoors(hm(21.0, 30.0)),
            ],
        ),
    ]
}
