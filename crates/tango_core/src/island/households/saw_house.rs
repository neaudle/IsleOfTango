// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Una has the other end of Torgny's saw. Rolf had it before her, and comes
//! down to see that she is doing it right.

use super::*;
use crate::island::stavewick;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::at(world, 1719.4, 1942.0);
    let sawing = || vec![(stavewick::sawing(1), "on one end of the long saw")];
    vec![
        home.person(
            "Una",
            "has one end of the Stavewick saw",
            build(Kind::Canine, 2.18, 1.2, 0.62, 0.25, [0xb5562f, 0xf6e6d0, 0x3a2620, 0x7a2f1e, 0x3f7a78, 0x4a4238], Extra::Scarf(0xe8c23a))
                .with_face(face(0x58b070, Marking::Blaze, 0xf6e6d0, Hair::Sweep, 0.35, 0.45, true))
                .wearing(Cut::Vest, 0xe8dcc0),
            vec![
                (hm(7.0, 40.0), 600.0, sawing()),
                (hm(11.0, 0.0), 60.0, vec![home.step(1.0, "shaking the sawdust out")]),
                (hm(13.0, 20.0), 600.0, sawing()),
                (hm(16.0, 30.0), 40.0, home.chores(&[Look::Barrel, Look::Tank])),
                (hm(18.0, 0.0), 60.0, vec![fire(world, Town::Stavewick, 1)]),
                indoors(hm(21.0, 0.0)),
            ],
        ),
        home.person(
            "Rolf",
            "sawed for forty years, and will tell you",
            build(Kind::Bear, 1.98, 1.36, 0.05, 0.6, [0x8d8a86, 0xe4e0d8, 0x55524e, 0xb8b4ae, 0x5a4a6a, 0x3c3a3a], Extra::Cap(0x5f4a34))
                .with_face(face(0x7aa0c0, Marking::Mask, 0x625f5c, Hair::Shag, 0.2, 0.5, false))
                .wearing(Cut::Jumper, 0xc8b890),
            vec![
                (hm(9.0, 0.0), 50.0, vec![(stavewick::at((6.6, 10.4), (3.4, 7.2), Act::Stand), "watching the saw, and saying nothing yet"), fire(world, Town::Stavewick, 2)]),
                (hm(12.0, 0.0), 60.0, vec![home.step(-1.0, "taking the air on the step")]),
                (hm(14.0, 0.0), 50.0, vec![fire(world, Town::Stavewick, 2), (stavewick::at((6.6, 10.4), (3.4, 7.2), Act::Stand), "telling them how it used to be done")]),
                (hm(17.0, 40.0), 60.0, vec![fire(world, Town::Stavewick, 0)]),
                indoors(hm(20.0, 40.0)),
            ],
        ),
    ]
}
