// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Brynja mends the western roads, and lives by the wettest bit of them.
//! What there is to build and what it is built from is `works`.

use super::*;
use crate::island::FORD_HOUSE;
use crate::works::MENDER;

pub(super) fn household(world: &World) -> Vec<Resident> {
    if world.spans.is_empty() {
        return Vec::new();
    }
    let home = Home::at(world, FORD_HOUSE.x, FORD_HOUSE.y - 3.5);
    let at = |x: f32, z: f32, way: Vec2, act: Act, line: &'static str| (Spot { at: Vec2::new(x, z), face: heading_to(way), act }, line);
    let work = vec![
        // At the end of the road, looking at the other end of it.
        at(2083.2, 2557.9, Vec2::new(-22.0, 4.2), Act::Stand, "looking at the far bank"),
        at(2093.2, 2554.6, Vec2::new(-1.0, -0.4), Act::Sort, "straightening old nails"),
        at(2086.6, 2562.6, Vec2::new(-1.0, 0.0), Act::Stand, "reading the depth staff in the ford"),
        at(2098.6, 2563.2, Vec2::new(-0.6, -1.0), Act::Tinker, "clearing the ditch by the road"),
    ];
    vec![home.person(
        MENDER,
        "keeps the western roads",
        build(Kind::Bear, 1.95, 1.22, 0.3, 0.3, [0x5a4336, 0xc9ab84, 0x2e211b, 0x2a1d17, 0x56616b, 0x3a3f36], Extra::Beanie(0xe07b2c))
            .with_face(face(0x6fa8a0, Marking::Mask, 0x35261f, Hair::Shag, 0.05, 0.6, true))
            .wearing(Cut::Vest, 0xe07b2c),
        vec![
            (hm(6.0, 50.0), 30.0, work.clone()),
            indoors(hm(12.0, 10.0)),
            (hm(13.0, 0.0), 30.0, work),
            (hm(18.0, 30.0), 60.0, vec![home.step(1.0, "watching the weather on the hill")]),
            indoors(hm(20.0, 40.0)),
        ],
    )]
}
