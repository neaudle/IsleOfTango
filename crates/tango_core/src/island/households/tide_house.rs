// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Edda walks the tideline at Wrack Sands.

use super::*;
use crate::island::WRACK_SANDS;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Tide House");
    let sands = || {
        if world.place_named(WRACK_SANDS).is_none() {
            return vec![home.step(1.0, Act::Watch)];
        }
        let stop = |x: f32, act| Spot { at: Vec2::new(x, 2564.5), face: heading_to(Vec2::Y), act };
        vec![stop(2900.0, Act::Watch), stop(2910.0, Act::Sip), stop(2921.0, Act::Watch)]
    };
    vec![
        home.person(
            "Edda",
            "walks the tideline at Wrack Sands",
            build(Kind::Canine, 1.86, 1.02, 0.55, 0.35, [0x9aa0a0, 0xe9e6da, 0x4d5558, 0xd8d6cc, 0xd98a2b, 0x46525c], Extra::Scarf(0x2f7f86))
                .with_face(face(0x5fb0a8, Marking::Mask, 0x5e676b, Hair::Long, 0.35, 0.5, false))
                .wearing(Cut::Smock, 0xe9e6da),
            vec![
                (hm(7.0, 10.0), 22.0, sands()),
                (hm(13.0, 0.0), 0.0, Vec::new()),
                (hm(13.0, 50.0), 22.0, sands()),
                inn(world, hm(20.0, 0.0)),
                indoors(hm(22.0, 10.0)),
            ],
        )
        // The best of it comes in on the worst of days.
        .hardy(),
    ]
}
