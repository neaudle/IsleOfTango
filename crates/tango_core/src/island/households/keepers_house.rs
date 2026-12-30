// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Corin keeps the light on the Lamp, across the Strand from everybody else.

use super::*;
use crate::island::lamp;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, lamp::KEEPERS);
    vec![home.person(
        "Corin",
        "keeps the light",
        build(Kind::Dragon, 2.42, 1.12, 0.95, 0.5, [0x3f5f6b, 0xd9d2b8, 0x2a3a42, 0xe8dcc0, 0x2c3f5c, 0x39332e], Extra::Scarf(0xc8432f))
            .with_face(face(0xe8b040, Marking::Blaze, 0xd9d2b8, Hair::Crest, 0.4, 0.2, true))
            .wearing(Cut::Coat, 0xe0b23c),
        vec![
            (hm(7.0, 0.0), 40.0, vec![home.step(1.0, Act::Sip), home.step(-1.0, Act::Sweep)]),
            (hm(9.0, 0.0), 60.0, vec![lamp::at_the_door(), lamp::by_the_bench(Act::Write)]),
            (hm(12.0, 0.0), 70.0, vec![lamp::on_the_bench(), lamp::by_the_bench(Act::Watch)]),
            (hm(15.0, 0.0), 45.0, home.chores(&[Look::Woodpile, Look::Line, Look::Tank])),
            (hm(17.0, 30.0), 80.0, vec![lamp::at_the_door()]),
            (hm(19.0, 0.0), 120.0, vec![lamp::on_the_bench()]),
            indoors(hm(22.0, 30.0)),
        ],
    )]
}
