// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Yrsa is nine, lives along the Bay Road and is out from the end of her
//! lessons until supper. She cannot leave a rover alone (see `people::young`).

use super::*;

pub(super) const OUTINGS: &[&str] = &["Cinder Strand", "Lantern Point", JETTY];

/// Wherever somebody is doing something worth watching, and a bit of
/// ground worth poking at on the way: the green where the skiff stands,
/// then round the edge of the depot yard.
pub(in crate::island) fn haunts(world: &World) -> Vec<Spot> {
    let green = tove::beside_skiff(world, -3.6, 1.9);
    vec![
        Spot { at: green, face: tove::hull(world), act: Act::Stand },
        spot(2603.6, 2370.4, -1.9, Act::Stand),
        spot(2606.2, 2381.0, 2.4, Act::Tinker),
        spot(2604.8, 2366.2, -1.2, Act::Stand),
    ]
}

/// The depot yard, and an hour or two of football with the east street in
/// the middle of the afternoon.
fn day(world: &World) -> Vec<(f32, Plan)> {
    let mut day = vec![(hm(11.0, 35.0), round(haunts(world), 45.0))];
    if let Some(spot) = super::super::kick_off(world, super::super::Town::Saltgrass, 5) {
        day.extend([(hm(15.0, 0.0), round(vec![spot], 130.0)), (hm(17.0, 0.0), round(haunts(world), 45.0))]);
    }
    day.push((hm(19.0, 0.0), Plan::Home));
    day
}

pub(super) fn resident(world: &World) -> Resident {
    Resident::new(
        "Yrsa",
        "is nine and wants to know how your rover works",
        build(Kind::Dragon, 1.24, 0.86, 0.62, 0.0, [0xcdb898, 0xf4ecd9, 0x5a4a3c, 0x3f6f6a, 0xd2452f, 0x30384a], Extra::None)
            .with_face(Features { iris: 0x4fc07a, marking: Marking::Spots, mark: 0x9a7650, hair: Hair::Shag, rest: 0.6, wry: 0.0, fang: true })
            .wearing(Cut::Baggy, 0xf4d35e),
        door(world, Vec2::new(2575.0, 2392.0), Look::House),
        day(world),
    )
    .young()
}

pub(super) fn work_line(act: Act, at: Vec2, _: bool) -> Option<&'static str> {
    Some(match act {
        Act::Stand if at.distance(SKIFF) < 9.0 => "watching Tove at her skiff",
        Act::Stand => "watching the depot yard",
        Act::Football => "out on the green for a game",
        Act::Tinker => "down in the grass, looking at something small",
        _ => return None,
    })
}
