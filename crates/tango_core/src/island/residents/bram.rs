// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Bram cards and bales the wool at Ramsfold, when the engine runs.

use super::*;

pub(super) const OUTINGS: &[&str] = &[LAMP_ROOMS, EAST_SLIP];

fn shed_door() -> Vec2 {
    RAMSFOLD + FOLD_ALONG * 11.5 + FOLD_SOUTH * 14.0
}

/// The top of the fleece crate by the wool shed door.
pub(in crate::island) fn fleece_box(world: &World) -> Vec3 {
    crate_top(world, shed_door() - FOLD_SOUTH * 3.1 - FOLD_ALONG * 0.5)
}

pub(super) fn resident(world: &World) -> Resident {
    // The engine, the fleece crate and back to the engine.
    let engine_at = shed_door() + FOLD_SOUTH * 3.3 - FOLD_ALONG * 0.6;
    let wool = vec![
        Spot { at: engine_at - FOLD_ALONG * 0.95, face: heading_to(FOLD_ALONG), act: Act::Tinker },
        Spot { at: fleece_box(world).xz() - FOLD_ALONG * 0.95, face: heading_to(FOLD_ALONG), act: Act::Sort },
        Spot { at: engine_at - FOLD_ALONG * 0.95, face: heading_to(FOLD_ALONG), act: Act::Tinker },
    ];
    Resident::new(
        "Bram",
        "works the wool shed at Ramsfold",
        build(Kind::Bear, 2.1, 1.3, 0.05, 0.5, [0xa98a63, 0xe6d8bd, 0x4a3a28, 0xa98a63, 0x55663a, 0x3a3d40], Extra::Apron(0x6e5a44))
            .with_face(Features { iris: 0x5a9ac0, marking: Marking::Plain, mark: 0x7d6242, hair: Hair::Bare, rest: 0.3, wry: 0.0, fang: false })
            .wearing(Cut::Jumper, 0xd8c48a),
        door(world, RAMSFOLD + FOLD_SOUTH * 30.0 - FOLD_ALONG * 20.0, Look::House),
        vec![(hm(7.0, 30.0), round(wool, 30.0)), (hm(18.0, 0.0), Plan::Home)],
    )
}

pub(super) fn work_line(act: Act, _: Vec2, _: bool) -> Option<&'static str> {
    Some(match act {
        Act::Tinker => "at the carding engine",
        Act::Listen => "listening to the carding engine run",
        Act::Sort => "sorting fleece",
        _ => return None,
    })
}
