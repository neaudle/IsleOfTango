// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Torgny runs the saw at Stavewick, or one end of it. Una has the other.

use super::*;
use crate::island::stavewick;

pub(super) const OUTINGS: &[&str] = &[SOUND];

pub(super) fn resident(world: &World) -> Resident {
    let (px, pz) = stavewick::PLANKS;
    let stacking = stavewick::at((px + 1.0, pz - 0.6), (px, pz - 0.6), Act::Sort);
    let logs = stavewick::at((1.6, 12.6), (1.6, 14.5), Act::Sort);
    let sawing = |from: f32, to: f32| [(from, round(vec![stavewick::sawing(0)], 600.0)), (to, round(vec![stacking, logs], 40.0))];
    let mut day = sawing(hm(8.0, 0.0), hm(11.0, 0.0)).to_vec();
    day.push((hm(12.0, 20.0), Plan::Home));
    day.extend(sawing(hm(13.5, 0.0), hm(16.5, 0.0)));
    day.push((hm(18.0, 0.0), Plan::Home));
    Resident::new(
        "Torgny",
        "runs the saw at Stavewick",
        build(Kind::Dragon, 2.36, 1.34, 0.8, 0.45, [0x4f6a4a, 0xd8d8b0, 0x2c3a2a, 0x2a2f26, 0xb0482e, 0x4a4034], Extra::Beanie(0xd9a441))
            .with_face(Features { iris: 0xe0b040, marking: Marking::Stripes, mark: 0x33472f, hair: Hair::Crest, rest: 0.15, wry: 0.3, fang: true })
            .wearing(Cut::Overalls, 0xd8c8a0),
        door(world, stavewick::yard(-20.0, -14.0), Look::House),
        day,
    )
}

pub(super) fn work_line(act: Act, at: Vec2, _: bool) -> Option<&'static str> {
    Some(match act {
        Act::Saw => "on one end of the long saw",
        Act::Sort if at.distance(stavewick::yard(1.6, 12.6)) < 2.0 => "choosing the next log",
        Act::Sort => "strapping up planks",
        _ => return None,
    })
}
