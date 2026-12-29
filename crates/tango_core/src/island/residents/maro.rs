// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Maro keeps the depot yard in the harbour village.

use super::*;

pub(super) const OUTINGS: &[&str] = &["Lantern Point", HUT, WEST_SLIP];

/// His day. Mid-afternoon he wanders down to see how the skiff is coming
/// on; once it is afloat, he watches it from the jetty road instead.
pub(in crate::island) fn day(world: &World, afloat: bool) -> Vec<(f32, Plan)> {
    // Out in the yard, in at his bench, and out again.
    let mut yard = vec![spot(2589.3, 2377.4, 0.0, Act::Sort)];
    yard.extend(crate::island::at_bench(world, 0, 0.6));
    yard.push(spot(2600.8, 2378.0, -FRAC_PI_2, Act::Stand));
    let waters = if afloat { crate::skiff::Waters::find(world) } else { None };
    let look_in = match waters {
        Some(w) => Spot { at: w.watch, face: heading_to(w.route[w.route.len() / 8] - w.watch), act: Act::Stand },
        None => Spot { at: tove::beside_skiff(world, -2.3, -0.6), face: tove::hull(world), act: Act::Stand },
    };
    let mut day = vec![(hm(6.0, 30.0), round(yard.clone(), 25.0)), (hm(15.0, 0.0), round(vec![look_in], 60.0)), (hm(15.0, 40.0), round(yard, 25.0)), (hm(18.0, 30.0), Plan::Home)];
    day.extend(evening(world, hm(19.0, 50.0), hm(22.0, 30.0)));
    day
}

pub(super) fn resident(world: &World) -> Resident {
    Resident::new(
        "Maro",
        "keeps the depot yard",
        build(Kind::Canine, 2.05, 1.12, 0.4, 0.25, [0xb7793f, 0xf0e2c4, 0x4a3020, 0x5a3a22, 0x2f5d73, 0x3a3d40], Extra::Cap(0xe0a81c))
            .with_face(Features { iris: 0xe0962a, marking: Marking::Mask, mark: 0x7a4a26, hair: Hair::Shag, rest: 0.45, wry: 0.2, fang: true })
            .wearing(Cut::Jumper, 0xe8b13c),
        door(world, Vec2::new(2613.6, 2391.6), Look::House),
        day(world, false),
    )
}

pub(super) fn work_line(act: Act, at: Vec2, _: bool) -> Option<&'static str> {
    Some(match act {
        Act::Stand if at.distance(SKIFF) < 8.0 => "seeing how Tove's skiff is coming on",
        Act::Stand if at.distance(Vec2::new(2642.0, 2541.0)) < 6.0 => "looking out over the bay for Tove's skiff",
        Act::Stand => "keeping an eye on the depot yard",
        Act::Sort if at.x < 2587.0 => "at the bench in the depot",
        Act::Sort => "going through the sorting crate",
        Act::Drink => "having an evening at the Slack Tide",
        _ => return None,
    })
}
