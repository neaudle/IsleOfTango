// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tove is doing up her skiff on the green beside the jetty road.

use super::*;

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

pub(super) fn resident(world: &World) -> Resident {
    let at_hull = |along: f32| Spot { at: beside_skiff(world, -1.28, along), face: hull(world), act: Act::Sand };
    Resident::new(
        "Tove",
        "is doing up her skiff on the green",
        build(Kind::Dragon, 2.2, 0.95, 0.62, 0.6, [0x8fa7b5, 0xe9e4d6, 0x3c4650, 0x2f3e5c, 0xc9a23a, 0x8fa7b5], Extra::Apron(0xd8cfb8)),
        door(world, Vec2::new(2649.8, 2427.0), Look::House),
        vec![(hm(7.0, 0.0), round(vec![at_hull(-1.25), at_hull(0.0), at_hull(1.25)], 20.0)), (hm(19.0, 0.0), Plan::Home)],
    )
}

pub(super) fn work_line(act: Act, _: Vec2, _: bool) -> Option<&'static str> {
    Some(match act {
        Act::Sand => "rubbing down her skiff",
        Act::Paint => "painting her skiff",
        _ => return None,
    })
}
