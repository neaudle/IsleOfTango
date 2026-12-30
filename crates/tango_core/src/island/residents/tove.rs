// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tove is happiest within sight of a boat.

use super::*;

fn day(world: &World) -> Vec<(f32, Plan)> {
    let mut day = vec![(hm(7.0, 0.0), round(vec![spot(2625.15, 2504.0, PI, Act::Watch)], 30.0)), (hm(19.0, 0.0), Plan::Home)];
    day.extend(evening(world, hm(19.0, 58.0), hm(22.0, 15.0)));
    day
}

pub(super) fn resident(world: &World) -> Resident {
    Resident::new(
        "Tove",
        build(Kind::Dragon, 2.2, 0.95, 0.62, 0.6, [0x8fa7b5, 0xe9e4d6, 0x3c4650, 0x2f3e5c, 0xc9a23a, 0x3d5468], Extra::Apron(0xd8cfb8))
            .with_face(Features { iris: 0x35b8a6, marking: Marking::Mask, mark: 0x5d7a8e, hair: Hair::Sweep, rest: 0.25, wry: 0.3, fang: false })
            .wearing(Cut::Smock, 0x2f6f86),
        door_of(world, "Skiff House"),
        day(world),
    )
}
