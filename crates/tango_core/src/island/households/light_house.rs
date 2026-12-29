// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Corin shares the house on Tern Holm with Vigdis (`residents/vigdis.rs`)
//! and counts what nests there. The holm is a small one: some days it is
//! the bench, and then the other end of the bench.

use super::*;
use crate::island::{HOLM, HOLM_BENCH, HOLM_HOUSE, LIGHT};

pub(super) fn household(world: &World) -> Vec<Resident> {
    // An island without the holm has nobody on it.
    if world.place_named(HOLM).is_none() {
        return Vec::new();
    }
    let home = Home::at(world, HOLM_HOUSE.x - 4.0, HOLM_HOUSE.y);
    let bench = world.obstacles.iter().find(|o| o.look == Look::Bench && o.centre.xz().distance(HOLM_BENCH) < 1.0);
    let sat = |side: f32| {
        bench.map(|b| {
            let out = b.dir_to_world(Vec3::Z).xz();
            let along = b.dir_to_world(Vec3::X).xz();
            (Spot { at: b.centre.xz() + along * side * 0.52 + out * PERCH, face: heading_to(out), act: Act::Sit }, "sat looking back at the village")
        })
    };
    let look = |x: f32, z: f32, line| {
        let at = Vec2::new(x, z);
        (Spot { at, face: heading_to(at - LIGHT), act: Act::Stand }, line)
    };
    let mut corin = home.person(
        "Corin",
        "counts the terns on Tern Holm",
        build(Kind::Bear, 1.98, 1.1, 0.05, 0.45, [0xc9a06a, 0xf4e8d0, 0x5a3f28, 0x7a5432, 0x4f7f6a, 0x3a3f46], Extra::Scarf(0xe9e4d6))
            .with_face(face(0x4a86a8, Marking::Plain, 0xf4e8d0, Hair::Sweep, 0.55, -0.1, false))
            .wearing(Cut::Jumper, 0x7fa3b0),
        vec![
            (hm(8.0, 0.0), 35.0, [Some(look(3155.0, 3222.0, "counting terns")), sat(-1.0), Some(look(3144.0, 3224.0, "writing down terns"))].into_iter().flatten().collect()),
            indoors(hm(12.0, 0.0)),
            (hm(13.0, 0.0), 45.0, [sat(1.0), Some(look(3155.0, 3222.0, "counting terns again")), Some(home.step(1.0, "airing the house"))].into_iter().flatten().collect()),
            (hm(18.0, 30.0), 90.0, sat(-1.0).into_iter().collect()),
            indoors(hm(21.0, 30.0)),
        ],
    );
    corin.outings = &[HOLM];
    vec![corin]
}
