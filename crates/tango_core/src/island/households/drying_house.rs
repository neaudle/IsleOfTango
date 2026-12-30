// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Osk dries more fish than the two of them can eat. Ferris has stopped
//! mentioning it.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Drying House");
    vec![
        home.person(
            "Osk",
            "dries more fish than anybody needs",
            build(Kind::Dragon, 2.12, 1.34, 0.62, 0.6, [0x4a6a62, 0xd6e2d0, 0x2a3e3a, 0x22302e, 0xb08a4a, 0x40403a], Extra::Apron(0xd8ccb0))
                .with_face(face(0xf0c050, Marking::Stripes, 0x2f4a44, Hair::Bare, 0.1, 0.3, true))
                .wearing(Cut::Overalls, 0xd8ccb0),
            vec![
                (hm(8.0, 0.0), 50.0, home.chores(&[Look::DryRack, Look::Tank])),
                (hm(12.0, 10.0), 60.0, vec![home.step(1.0, "reckoning up the fish")]),
                (hm(14.0, 0.0), 50.0, home.chores(&[Look::DryRack])),
                (hm(17.0, 20.0), 70.0, vec![home.step(1.0, "putting the evening to rights")]),
                inn(world, hm(20.0, 0.0)),
                indoors(hm(22.0, 10.0)),
            ],
        ),
        home.person(
            "Ferris",
            "paints signs, when there are any to paint",
            build(Kind::Canine, 1.84, 0.96, 0.6, 0.35, [0xe8d8c8, 0xfdf8f0, 0xa08878, 0xc0705a, 0x4a4a7a, 0x3a3a44], Extra::None)
                .with_face(face(0xd06a8a, Marking::Plain, 0xc8b4a0, Hair::Long, 0.25, 0.55, false))
                .wearing(Cut::Smock, 0xd06a8a),
            vec![
                (hm(9.0, 20.0), 60.0, vec![home.hand(Look::DryRack).unwrap_or(home.step(-1.0, "smelling fish"))]),
                (hm(11.0, 50.0), 60.0, vec![home.step(-1.0, "thinking of a colour")]),
                (hm(15.0, 10.0), 60.0, vec![yard(Town::Saltgrass, 0.0)]),
                (hm(17.0, 30.0), 70.0, vec![home.step(-1.0, "letting Osk talk")]),
                indoors(hm(20.0, 50.0)),
            ],
        ),
    ]
}
