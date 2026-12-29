// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Milla bakes for Stavewick, when there is flour to do it with.

use super::*;
use crate::island::stavewick;

pub(super) const OUTINGS: &[&str] = &[SOUND];

pub(super) fn resident(world: &World) -> Resident {
    let (bin, step) = (stavewick::BIN, (8.0, -4.4));
    let day = vec![
        stavewick::at((bin.0 - 0.95, bin.1), bin, Act::Sort),
        stavewick::at(step, (0.0, 1.0), Act::Stand),
    ];
    Resident::new(
        "Milla",
        "bakes for Stavewick",
        build(Kind::Bear, 1.94, 1.28, 0.06, 0.4, [0xe9dcc4, 0xfbf6ea, 0xb39b78, 0xc06a3c, 0x7a9ab0, 0x4a4640], Extra::Apron(0xf4f0e4))
            .with_face(Features { iris: 0x6a8a3a, marking: Marking::Spots, mark: 0xcdb48c, hair: Hair::Long, rest: 0.55, wry: 0.15, fang: false })
            .wearing(Cut::Jumper, 0xe08a5a),
        door(world, stavewick::bakehouse().0, Look::House),
        vec![(hm(7.0, 0.0), round(day.clone(), 45.0)), (hm(12.0, 30.0), Plan::Home), (hm(13.0, 30.0), round(day, 60.0)), (hm(19.0, 0.0), Plan::Home)],
    )
}

pub(super) fn work_line(act: Act, _: Vec2, _: bool) -> Option<&'static str> {
    Some(match act {
        Act::Sort => "seeing how far the flour will go",
        Act::Stand => "letting the oven get on with it",
        _ => return None,
    })
}
