// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Renn keeps the relay going up at Windy Saddle.

use super::*;

pub(super) const OUTINGS: &[&str] = &["The Kettle", "Cinder Strand", HUT];

pub(super) fn resident(world: &World) -> Resident {
    let mast = Vec2::new(2845.1, 1654.9);
    let saddle = vec![
        spot(mast.x, mast.y, heading_to(RELAY - mast), Act::Tinker),
        spot(2845.6, 1660.2, PI, Act::Stand),
        spot(mast.x, mast.y, heading_to(RELAY - mast), Act::Tinker),
    ];
    Resident::new(
        "Renn",
        "keeps the relay going up at Windy Saddle",
        build(Kind::Hare, 2.3, 0.86, 0.5, 0.1, [0xd9d2c0, 0xf6f3ea, 0x6b6258, 0xa8322d, 0x3f7f4f, 0x2b2d30], Extra::Scarf(0xeb792a))
            .with_face(Features { iris: 0xd0553a, marking: Marking::Plain, mark: 0xb8ab92, hair: Hair::Sweep, rest: -0.1, wry: 0.4, fang: false })
            .wearing(Cut::Coat, 0xd8543a),
        door(world, Vec2::new(2840.5, 1650.0), Look::Bunker),
        vec![(hm(8.0, 0.0), round(saddle, 30.0)), (hm(21.0, 0.0), Plan::Home)],
    )
}

pub(super) fn work_line(act: Act, at: Vec2, under_way: bool) -> Option<&'static str> {
    Some(match act {
        Act::Tinker if at.distance(super::super::DISH) < 5.0 => if under_way { "fitting the new part to the dish" } else { "going over the dish again, one part short" },
        Act::Tinker => "at work on the relay",
        Act::Listen => "listening to the relay run",
        Act::Stand => "looking out over the bay",
        _ => return None,
    })
}
