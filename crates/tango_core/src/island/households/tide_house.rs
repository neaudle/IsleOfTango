// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Edda walks the tideline at Wrack Sands and is building a whale out of
//! what she finds there (`drift.rs`).

use super::*;
use crate::drift::{EDDA, Yard};

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Tide House");
    let sands = || {
        let Some(yard) = Yard::find(world) else { return vec![home.step(1.0, "looking at the sea")] };
        let look = |at: Vec2, to: Vec2, act, line| (Spot { at, face: heading_to(to - at), act }, line);
        let sea = Vec2::Y * 30.0;
        let [a, b, c] = yard.beat();
        let (rib, nose) = (yard.beside(0.9, 1.0), yard.along(-3.0) + Vec2::new(0.0, 0.8));
        vec![
            look(a, a + sea, Act::Stand, "seeing what the tide has left"),
            look(rib, yard.along(0.9), Act::Sand, "rubbing down a rib"),
            look(b, b + sea, Act::Stand, "looking the tideline over"),
            look(nose, yard.along(1.0), Act::Stand, "standing back to look at the whale"),
            look(c, c + sea, Act::Stand, "seeing what the tide has left"),
        ]
    };
    vec![
        home.person(
            EDDA,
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
