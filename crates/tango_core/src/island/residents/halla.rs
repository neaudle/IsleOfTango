// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Halla runs the ferry across the Narrows. Her place is on its deck,
//! wherever that is.

use super::*;

pub(super) const OUTINGS: &[&str] = &[EAST_SLIP, WEST_SLIP, "Ramsfold"];

pub(super) fn resident(world: &World) -> Resident {
    Resident::new(
        "Halla",
        "runs the ferry across the Narrows",
        build(Kind::Dragon, 2.0, 1.1, 0.5, 0.35, [0x4d6b5a, 0xd9d6b8, 0x2c3a33, 0x23312b, 0x1f3550, 0x2b2d30], Extra::Cap(0xe9e4d6))
            .with_face(Features { iris: 0xf0b92e, marking: Marking::Stripes, mark: 0x26382f, hair: Hair::Crest, rest: 0.2, wry: 0.9, fang: true })
            .wearing(Cut::Coat, 0xd9ab3c),
        door(world, Vec2::new(3527.3, 2511.5), Look::House),
        vec![(hm(4.0, 50.0), round(vec![spot(SLIP_WEST.x, SLIP_WEST.y, 0.0, Act::Stand)], 60.0)), (hm(21.0, 20.0), Plan::Home)],
    )
    .stationed(Vec2::new(-1.65, 0.4))
}

pub(super) fn work_line(_: Act, _: Vec2, under_way: bool) -> Option<&'static str> {
    Some(if under_way { "at the wheel" } else { "waiting on sailing time" })
}
