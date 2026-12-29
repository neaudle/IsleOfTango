// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Geir keeps the road over the pass open, with a shovel mostly, and lives
//! where he can see who comes down it.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::at(world, 1759.3, 1913.1);
    vec![home.person(
        "Geir",
        "keeps the pass road open",
        build(Kind::Bear, 2.28, 1.32, 0.06, 0.3, [0x54382a, 0xc8a882, 0x2e1f18, 0x33241c, 0xe07a2a, 0x3a3e42], Extra::Beanie(0x2f4f5f))
            .with_face(face(0x90b0c8, Marking::Plain, 0x3e2a20, Hair::Crest, 0.1, 0.3, false))
            .wearing(Cut::Coat, 0x5a4a2a),
        vec![
            (hm(7.0, 30.0), 45.0, home.chores(&[Look::Woodpile, Look::Tank, Look::Line])),
            (hm(11.0, 20.0), 60.0, vec![home.step(1.0, "watching the road for anybody in trouble")]),
            (hm(13.0, 10.0), 45.0, home.chores(&[Look::Tank, Look::Woodpile])),
            (hm(16.0, 0.0), 50.0, vec![board(Town::Stavewick, 0.5)]),
            (hm(17.0, 30.0), 60.0, vec![fire(world, Town::Stavewick, 4)]),
            indoors(hm(21.0, 10.0)),
        ],
    )]
}
