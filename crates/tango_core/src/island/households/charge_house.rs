// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Bente keeps the charging posts at Saltgrass going: the one at the depot
//! first thing, and the one at the end of the jetty after dinner.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::at(world, 2532.8, 2403.4);
    // An island without a post to mend still has a front step.
    let post = |look: Look, x: f32, z: f32| vec![charger(world, look, x, z).unwrap_or(home.step(1.0, "taking the air on the step"))];
    vec![home.person(
        "Bente",
        "keeps the charging posts going",
        build(Kind::Bear, 1.74, 1.18, 0.05, 0.25, [0x9a6a48, 0xf2e2ca, 0x5a3c28, 0x33241c, 0x3f6a5c, 0x3c4048], Extra::Cap(0xd8703a))
            .with_face(face(0x7a9a48, Marking::Blaze, 0xf2e2ca, Hair::Shag, 0.45, 0.5, false))
            .wearing(Cut::Jumper, 0xc8553a),
        vec![
            (hm(6.0, 50.0), 500.0, post(Look::Charger, 2590.6, 2358.0)),
            (hm(10.0, 0.0), 45.0, vec![fire(world, Town::Saltgrass, 2)]),
            indoors(hm(11.0, 0.0)),
            (hm(12.0, 30.0), 500.0, post(Look::JettyCharger, 2646.9, 2567.0)),
            (hm(17.0, 10.0), 60.0, vec![home.step(1.0, "wiping her hands on her jumper")]),
            indoors(hm(20.0, 0.0)),
        ],
    )]
}
