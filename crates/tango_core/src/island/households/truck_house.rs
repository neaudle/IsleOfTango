// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Bente drives the island truck. When it is nearly time to go she is at
//! the wheel, whatever this says (`people::lift`); in between she is
//! usually underneath it.

use super::*;
use crate::truck::{self, YARD};

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::at(world, 2532.8, 2403.4);
    let beside = |x: f32, z: f32, act: Act, line: &'static str| {
        let (at, face) = truck::beside(YARD, x, z);
        (Spot { at, face, act }, line)
    };
    let under = || vec![beside(1.35, -2.35, Act::Tinker, "seeing to a wheel on the truck"), beside(1.4, 0.35, Act::Sand, "rubbing down the rust on the truck")];
    vec![
        home.person(
            "Bente",
            "drives the island truck",
            build(Kind::Bear, 1.74, 1.18, 0.05, 0.25, [0x9a6a48, 0xf2e2ca, 0x5a3c28, 0x33241c, 0x3f6a5c, 0x3c4048], Extra::Cap(0xd8703a))
                .with_face(face(0x7a9a48, Marking::Blaze, 0xf2e2ca, Hair::Shag, 0.45, 0.5, false))
                .wearing(Cut::Jumper, 0xc8553a),
            vec![
                (hm(6.0, 50.0), 45.0, under()),
                (hm(11.0, 25.0), 45.0, under()),
                (hm(15.0, 25.0), 45.0, under()),
                (hm(19.0, 25.0), 45.0, under()),
                indoors(hm(22.0, 50.0)),
            ],
        )
        .at_the_wheel(),
    ]
}
