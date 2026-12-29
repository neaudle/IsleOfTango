// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Ibuki fishes off the end of Saltgrass Jetty.

use super::*;

pub(super) const OUTINGS: &[&str] = &["Cinder Strand", WEST_SLIP];

pub(super) fn resident(world: &World) -> Resident {
    let jetty = vec![
        spot(2643.6, 2571.0, PI, Act::Fish),
        spot(2643.6, 2571.0, PI, Act::Fish),
        spot(2642.3, 2562.6, -FRAC_PI_2, Act::Sort),
    ];
    Resident::new(
        "Ibuki",
        "fishes off the end of Saltgrass Jetty",
        build(Kind::Bear, 1.95, 1.36, 0.06, 0.45, [0x5b4a3f, 0xcbb89a, 0x2e2622, 0x5b4a3f, 0x8a2f3b, 0x4b5340], Extra::Beanie(0x1f7a78))
            .with_face(Features { iris: 0xc98a3a, marking: Marking::Mask, mark: 0x3a2d26, hair: Hair::Bare, rest: -0.25, wry: 0.2, fang: false })
            .wearing(Cut::Overalls, 0xc9b27a),
        door(world, Vec2::new(2690.2, 2420.4), Look::House),
        vec![
            (hm(6.0, 0.0), round(jetty.clone(), 30.0)),
            (hm(10.0, 0.0), Plan::Home),
            (hm(11.0, 30.0), round(jetty, 30.0)),
            (hm(19.0, 30.0), Plan::Home),
        ],
    )
    // Fish bite in the rain.
    .hardy()
}

pub(super) fn work_line(act: Act, _: Vec2, _: bool) -> Option<&'static str> {
    Some(match act {
        Act::Fish => "fishing off the end of the jetty",
        Act::Sort => "seeing to his gear",
        _ => return None,
    })
}
