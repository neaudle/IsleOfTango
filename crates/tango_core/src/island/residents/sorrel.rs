// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Sorrel keeps the sheep at Ramsfold, and goes down to see the afternoon
//! boat in.

use super::*;

pub(super) const OUTINGS: &[&str] = &[LAMP_ROOMS, EAST_SLIP];

pub(super) fn resident(world: &World) -> Resident {
    // The pen gate and the far corner of the pen.
    let pen_side = vec![
        // Beside the gate, not in it: the flock comes through there.
        Spot { at: PEN + FOLD_SOUTH * (PEN_HALF.y + 1.0) + FOLD_ALONG * 2.1, face: heading_to(-FOLD_SOUTH), act: Act::Stand },
        Spot { at: PEN - FOLD_ALONG * (PEN_HALF.x + 0.9) - FOLD_SOUTH * 1.5, face: heading_to(FOLD_ALONG), act: Act::Sort },
        Spot { at: PEN + FOLD_SOUTH * (PEN_HALF.y + 0.9) + FOLD_ALONG * 3.0, face: heading_to(-FOLD_SOUTH), act: Act::Stand },
    ];
    // The near edge of the walk, where she stands among them.
    let on_walk = Spot { at: crate::flock::WALK + FOLD_SOUTH * 8.0, face: heading_to(-FOLD_SOUTH), act: Act::Stand };
    Resident::new(
        "Sorrel",
        "keeps the sheep at Ramsfold",
        build(Kind::Canine, 1.9, 0.98, 0.45, 0.2, [0x2f2c2a, 0xe8e2d2, 0x1d1b1a, 0x2f2c2a, 0x9a3b2e, 0x5a5346], Extra::Scarf(0xd9c36a))
            .with_face(Features { iris: 0x9ccf4e, marking: Marking::Blaze, mark: 0xe8e2d2, hair: Hair::Long, rest: 0.1, wry: 0.5, fang: false })
            .wearing(Cut::Vest, 0xe6dcc6),
        door(world, RAMSFOLD - FOLD_SOUTH * 12.0 + FOLD_ALONG * 14.0, Look::House),
        vec![
            // To the gate for them, up the hill with them behind her, and back to the pen's odd jobs.
            (hm(6.0, 35.0), round(vec![pen_side[0]], 60.0)),
            (hm(7.0, 0.0), round(vec![on_walk], 60.0)),
            (hm(7.0, 50.0), round(pen_side.clone(), 35.0)),
            // It is a long walk down: she sets out well before the boat is due.
            (hm(13.0, 15.0), round(vec![Spot { at: on_slip(true, 24.0, 1.9), face: heading_to(SLIP_WEST - SLIP_EAST), act: Act::Stand }], 60.0)),
            // Straight up to the walk from the boat, to stand among them until it is time, and down to see them in.
            (hm(16.0, 10.0), round(vec![on_walk], 60.0)),
            (hm(18.0, 40.0), round(vec![pen_side[0]], 60.0)),
            (hm(19.0, 45.0), Plan::Home),
        ],
    )
}

pub(super) fn work_line(act: Act, at: Vec2, _: bool) -> Option<&'static str> {
    Some(match act {
        Act::Stand if at.distance(SLIP_EAST) < 60.0 => "waiting for the boat to come in",
        Act::Stand if at.distance(crate::flock::WALK) < 30.0 => "standing among her sheep",
        Act::Stand => "minding the pen gate",
        Act::Sort => "seeing to the pen",
        _ => return None,
    })
}
