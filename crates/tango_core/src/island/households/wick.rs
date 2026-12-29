// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Wick looks after the lamps on Ramsfold's poles, and meets the boat.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::at(world, 5470.1, 2404.6);
    vec![home.person(
        "Wick",
        "looks after Ramsfold's lamps",
        build(Kind::Hare, 2.18, 1.0, 0.3, 0.55, [0xb8b4ae, 0xf2f0ea, 0x5e5a56, 0x6a6a72, 0x9a7a2c, 0x34383a], Extra::Cap(0x2f4a5a))
            .with_face(face(0xd07030, Marking::Mask, 0x6c6864, Hair::Sweep, -0.1, 0.35, false))
            .wearing(Cut::Coat, 0x2f4a5a),
        vec![
            (hm(8.0, 20.0), 45.0, home.chores(&[Look::Line, Look::Woodpile])),
            (hm(12.0, 40.0), 80.0, vec![(Spot { at: on_slip(true, 26.0, 3.4), face: heading_to(on_slip(true, 0.0, 0.0) - on_slip(true, 26.0, 0.0)), act: Act::Stand }, "waiting to see who is on the boat")]),
            (hm(16.0, 30.0), 45.0, home.chores(&[Look::Woodpile])),
            (hm(18.0, 55.0), 60.0, vec![fire(world, Town::Ramsfold, 6)]),
            indoors(hm(21.0, 10.0)),
        ],
    )]
}
