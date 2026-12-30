// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tove is doing up her skiff on the green beside the jetty road.

use super::*;

/// The box her tools live in, on the green.
pub(in crate::island) const TOOL_BOX: Vec2 = Vec2::new(2639.4, 2455.4);

pub(super) const OUTINGS: &[&str] = &["Mirror Tarn", JETTY];

fn day(world: &World) -> Vec<(f32, Plan)> {
    let gear = vec![spot(TOOL_BOX.x - 0.85, TOOL_BOX.y, FRAC_PI_2, Act::Sort)];
    let mut day = vec![(hm(7.0, 0.0), round(gear.clone(), 30.0))];
    if let Some(waters) = crate::skiff::Waters::find(world) {
        let by_boat = vec![Spot { at: waters.stand, face: heading_to(waters.berth - waters.stand), act: Act::Stand }];
        let [morning, afternoon] = crate::skiff::OUTINGS;
        day.extend([(morning.0, round(by_boat.clone(), 60.0)), (hm(11.0, 45.0), round(gear.clone(), 30.0)), (afternoon.0, round(by_boat, 60.0)), (hm(17.0, 45.0), round(gear, 30.0))]);
    }
    day.push((hm(19.0, 0.0), Plan::Home));
    day.extend(evening(world, hm(19.0, 58.0), hm(22.0, 15.0)));
    day
}

pub(super) fn resident(world: &World) -> Resident {
    Resident::new(
        "Tove",
        "takes her skiff round the bay",
        build(Kind::Dragon, 2.2, 0.95, 0.62, 0.6, [0x8fa7b5, 0xe9e4d6, 0x3c4650, 0x2f3e5c, 0xc9a23a, 0x3d5468], Extra::Apron(0xd8cfb8))
            .with_face(Features { iris: 0x35b8a6, marking: Marking::Mask, mark: 0x5d7a8e, hair: Hair::Sweep, rest: 0.25, wry: 0.3, fang: false })
            .wearing(Cut::Smock, 0x2f6f86),
        door(world, Vec2::new(2649.8, 2427.0), Look::House),
        day(world),
    )
}

pub(super) fn work_line(act: Act, _: Vec2, _: bool) -> Option<&'static str> {
    Some(match act {
        Act::Stand => "down on the beach by her skiff",
        Act::Sort => "going through her boat gear",
        Act::Drink => "having an evening at the Slack Tide",
        _ => return None,
    })
}
