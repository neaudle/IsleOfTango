// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tove is doing up her skiff on the green beside the jetty road.

use super::*;

/// The box her tools live in, on the green.
pub(in crate::island) const TOOL_BOX: Vec2 = Vec2::new(2639.4, 2455.4);

pub(super) const OUTINGS: &[&str] = &["Mirror Tarn", JETTY];

fn skiff(world: &World) -> Option<Obstacle> {
    world.obstacles.iter().find(|o| o.look == Look::Skiff).copied()
}

/// A spot on the skiff's road side: out from the hull, and bow to stern.
pub(in crate::island) fn beside_skiff(world: &World, across: f32, along: f32) -> Vec2 {
    skiff(world).map_or(SKIFF, |o| o.centre.xz() + o.dir_to_world(Vec3::new(across, 0.0, along)).xz())
}

/// The heading that faces the hull from the road side.
pub(in crate::island) fn hull(world: &World) -> f32 {
    skiff(world).map_or(FRAC_PI_2, |o| heading_to(o.dir_to_world(Vec3::X).xz()))
}

/// The heading along the keel, and the way out from the hull on the road side.
pub(in crate::island) fn keel(world: &World) -> (f32, Vec2) {
    skiff(world).map_or((0.0, Vec2::NEG_X), |o| (heading_to(o.dir_to_world(Vec3::Z).xz()), o.dir_to_world(Vec3::NEG_X).xz()))
}

/// Her day. With the boat on its trestles she works along the hull. Once
/// it is afloat she is down at the beach for two outings, and seeing to
/// her gear on the green between them.
pub(in crate::island) fn day(world: &World, afloat: bool) -> Vec<(f32, Plan)> {
    let at_hull = |along: f32| Spot { at: beside_skiff(world, -1.28, along), face: hull(world), act: Act::Sand };
    let waters = if afloat { crate::skiff::Waters::find(world) } else { None };
    let night = evening(world, hm(19.0, 58.0), hm(22.0, 15.0));
    let Some(waters) = waters else {
        let day = vec![(hm(7.0, 0.0), round(vec![at_hull(-1.25), at_hull(0.0), at_hull(1.25)], 20.0)), (hm(19.0, 0.0), Plan::Home)];
        return day.into_iter().chain(night).collect();
    };
    let gear = vec![spot(TOOL_BOX.x - 0.85, TOOL_BOX.y, FRAC_PI_2, Act::Sort)];
    let by_boat = vec![Spot { at: waters.stand, face: heading_to(waters.berth - waters.stand), act: Act::Stand }];
    let [morning, afternoon] = crate::skiff::OUTINGS;
    let day = vec![
        (hm(7.0, 0.0), round(gear.clone(), 30.0)),
        (morning.0, round(by_boat.clone(), 60.0)),
        (hm(11.0, 45.0), round(gear.clone(), 30.0)),
        (afternoon.0, round(by_boat, 60.0)),
        (hm(17.0, 45.0), round(gear, 30.0)),
        (hm(19.0, 0.0), Plan::Home),
    ];
    day.into_iter().chain(night).collect()
}

pub(super) fn resident(world: &World) -> Resident {
    Resident::new(
        "Tove",
        "is doing up her skiff on the green",
        build(Kind::Dragon, 2.2, 0.95, 0.62, 0.6, [0x8fa7b5, 0xe9e4d6, 0x3c4650, 0x2f3e5c, 0xc9a23a, 0x3d5468], Extra::Apron(0xd8cfb8))
            .with_face(Features { iris: 0x35b8a6, marking: Marking::Mask, mark: 0x5d7a8e, hair: Hair::Sweep, rest: 0.25, wry: 0.3, fang: false })
            .wearing(Cut::Smock, 0x2f6f86),
        door(world, Vec2::new(2649.8, 2427.0), Look::House),
        day(world, false),
    )
}

pub(super) fn work_line(act: Act, at: Vec2, _: bool) -> Option<&'static str> {
    Some(match act {
        Act::Sand => "rubbing down her skiff",
        Act::Paint => "painting her skiff",
        Act::Stand if at.distance(SKIFF) < 8.0 => "looking her skiff over",
        Act::Stand => "down on the beach by her skiff",
        Act::Sort => "going through her boat gear",
        Act::Drink => "having an evening at the Slack Tide",
        _ => return None,
    })
}
