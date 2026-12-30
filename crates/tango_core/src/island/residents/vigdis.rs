// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Vigdis keeps the light on Tern Holm, when there is oil for it.

use super::*;
use crate::island::{HOLM, HOLM_BENCH, LIGHT};

pub(super) const OUTINGS: &[&str] = &[HOLM];

pub(super) fn resident(world: &World) -> Resident {
    let door = door(world, crate::island::HOLM_HOUSE, Look::House);
    // The west face of the tower, where the tools are, and the top of the
    // road, where anybody coming over is seen first.
    let at = |off: Vec2, act: Act| Spot { at: LIGHT + off, face: heading_to(-off), act };
    let sands = Vec2::new(3131.6, 3198.2);
    let look_out = Spot { at: sands, face: heading_to(Vec2::new(3110.0, 3080.0) - sands), act: Act::Watch };
    let west = Spot { at: HOLM_BENCH + Vec2::new(-2.2, 1.6), face: heading_to(RELAY - HOLM_BENCH), act: Act::Watch };
    let work = vec![at(Vec2::new(-2.25, 0.2), Act::Tinker), look_out, at(Vec2::new(-0.3, -2.25), Act::Sort), west];
    Resident::new(
        "Vigdis",
        "keeps the light on Tern Holm",
        build(Kind::Hare, 2.22, 0.94, 0.5, 0.35, [0x6f6a66, 0xe9e3d8, 0x35312f, 0xd9d4c8, 0x27485c, 0x2b2d30], Extra::Beanie(0xc8402f))
            .with_face(Features { iris: 0xd9a030, marking: Marking::Blaze, mark: 0xe9e3d8, hair: Hair::Bare, rest: 0.25, wry: 0.3, fang: false })
            .wearing(Cut::Coat, 0xe0a81c),
        door,
        vec![(hm(6.0, 40.0), round(work.clone(), 35.0)), (hm(12.0, 0.0), Plan::Home), (hm(12.0, 50.0), round(work, 35.0)), (hm(22.0, 40.0), Plan::Home)],
    )
}
