// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Kaede grows salad under lamps in the old bunker on the Table.

use super::*;

pub(super) const OUTINGS: &[&str] = &["Ramsfold", EAST_SLIP];

pub(super) fn resident(world: &World) -> Resident {
    let lamp_rooms = vec![
        spot(6365.8, 1659.6, -FRAC_PI_2, Act::Sort),
        spot(6363.3, 1664.0, -FRAC_PI_2, Act::Tinker),
        spot(6365.7, 1668.6, -FRAC_PI_2, Act::Sort),
        spot(6379.5, 1664.6, FRAC_PI_2, Act::Stand),
    ];
    Resident::new(
        "Kaede",
        "grows greens in the Lamp Rooms",
        build(Kind::Hare, 2.15, 0.9, 0.4, 0.3, [0x8a6f5c, 0xf0e6d6, 0x4c3b30, 0x3b2a22, 0x7a4f8a, 0x4b5340], Extra::Beanie(0xc7d36a))
            .with_face(Features { iris: 0x9a6fd0, marking: Marking::Blaze, mark: 0xf0e6d6, hair: Hair::Long, rest: 0.3, wry: 0.0, fang: false })
            .wearing(Cut::Smock, 0xe8c84a),
        door(world, Vec2::new(6359.6, 1664.0), Look::Bunker),
        vec![(hm(7.0, 0.0), round(lamp_rooms, 40.0)), (hm(20.0, 0.0), Plan::Home)],
    )
}

pub(super) fn work_line(act: Act, _: Vec2, _: bool) -> Option<&'static str> {
    Some(match act {
        Act::Sort => "picking over the salad trays",
        Act::Tinker => "seeing to the lamps",
        Act::Stand => "taking the air outside the Lamp Rooms",
        _ => return None,
    })
}
