// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Greta keeps the Slack Tide and sleeps over it. She has heard all of them
//! before, and laughs in the right place every time.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let Some(step) = crate::island::inn_step(world) else { return Vec::new() };
    let home = Home::at(world, step.at.x, step.at.y);
    let mut greta = home.person(
        "Greta",
        "keeps the Slack Tide",
        build(Kind::Bear, 2.12, 1.22, 0.05, 0.3, [0x8a5a3a, 0xf0dcc0, 0x4a2c1c, 0xc8c0b4, 0x8c3a2d, 0x3a3f46], Extra::Apron(0xe9e4d6))
            .with_face(face(0x5a8f5a, Marking::Blaze, 0xf0dcc0, Hair::Long, 0.5, 0.35, false))
            .wearing(Cut::Jumper, 0xe0b04a),
        vec![
            (hm(9.0, 40.0), 50.0, vec![home.step(1.0, "letting last night out of the front door")]),
            indoors(hm(10.4, 0.0)),
            (hm(12.0, 20.0), 60.0, vec![home.step(-1.0, "seeing who looks thirsty")]),
            indoors(hm(13.0, 20.0)),
            (hm(15.0, 0.0), 50.0, vec![home.step(1.0, "counting heads going by")]),
            indoors(hm(15.0, 50.0)),
        ],
    );
    greta.keeps_bar = true;
    vec![greta]
}
