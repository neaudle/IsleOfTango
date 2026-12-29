// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Sanna keeps Kettle Spring: the pool, the towels and the peace. Learned the
//! trade from a book about somewhere else, and has made up the rest.

use super::*;
use crate::island::{SANNA_SEAT, SPRING,SPRING_HOUSE, TOWELS, bathing};

pub(super) const OUTINGS: &[&str] = &["Mirror Tarn", JETTY];

pub(super) fn resident(world: &World) -> Resident {
    let down = (SPRING.gap - SPRING.vent).normalize();
    let beside = SPRING.gap + down * 2.6 - down.perp() * 1.7;
    let hanging = TOWELS + Vec2::new(0.4, 0.62);
    let mut stops: Vec<Spot> = bathing(world, SANNA_SEAT).into_iter().collect();
    stops.extend([
        Spot { at: beside, face: heading_to(SPRING.gap - beside), act: Act::Listen },
        Spot { at: hanging, face: heading_to(TOWELS - hanging), act: Act::Hang },
    ]);
    Resident::new(
        "Sanna",
        "keeps Kettle Spring, and a towel for everybody",
        build(Kind::Canine, 1.88, 1.12, 0.72, 0.3, [0xf4f3ee, 0xffffff, 0xb9c0c6, 0xe4e6e4, 0x35568a, 0x2f3a4c], Extra::Scarf(0xd9553f))
            .with_face(Features { iris: 0x4aa3c4, marking: Marking::Plain, mark: 0xd5dade, hair: Hair::Shag, rest: 0.6, wry: 0.1, fang: false })
            .wearing(Cut::Coat, 0xf0e6cc),
        door(world, SPRING_HOUSE, Look::House),
        vec![(hm(8.0, 0.0), round(stops, 50.0)), (hm(21.0, 0.0), Plan::Home)],
    )
}

pub(super) fn work_line(act: Act, _: Vec2, _: bool) -> Option<&'static str> {
    Some(match act {
        Act::Listen => "listening to the water come down",
        Act::Hang => "hanging out towels",
        Act::Soak | Act::Stand => "seeing to the bath",
        _ => return None,
    })
}
