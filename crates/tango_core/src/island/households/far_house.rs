// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Sorrel lives over the mountain, where the Far Road ends, and goes along the
//! strand after every tide to see what it has brought.

use super::*;
use crate::island::saltgrass::FAR_HOUSE;

/// Down the beach from here to the last ground no tide covers.
fn tideline(world: &World, x: f32, act: Act) -> Option<Spot> {
    let at = (0..120).map(|k| Vec2::new(x, 930.0 - k as f32)).take_while(|p| world.height(p.x, p.y) > 0.6).last()?;
    clear_of_things(world, at, 0.8).then_some(Spot { at, face: 0.2, act })
}

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, FAR_HOUSE);
    let beach = |acts: [(f32, Act); 3]| acts.into_iter().filter_map(|(x, act)| tideline(world, x, act)).collect::<Vec<_>>();
    vec![home.person(
        "Sorrel",
        "keeps the far shore company",
        build(Kind::Hare, 1.72, 0.94, 0.05, 0.35, [0x8a5a3a, 0xead8bc, 0x5a3826, 0x4a2c1c, 0x2f6a62, 0x4a4238], Extra::Scarf(0xe0a83a))
            .with_face(face(0x3f8f86, Marking::Blaze, 0xead8bc, Hair::Long, 0.25, 0.2, false))
            .wearing(Cut::Coat, 0xe8dcc0),
        vec![
            (hm(6.0, 0.0), 40.0, beach([(2984.0, Act::Watch), (2996.0, Act::Tinker), (2972.0, Act::Write)])),
            (hm(9.0, 30.0), 50.0, home.chores(&[Look::DryRack, Look::Woodpile])),
            (hm(12.0, 0.0), 40.0, vec![home.step(1.0, Act::Sip)]),
            (hm(13.0, 0.0), 45.0, home.chores(&[Look::Dinghy, Look::DryRack])),
            (hm(16.0, 0.0), 35.0, beach([(2970.0, Act::Tinker), (2990.0, Act::Tinker), (2980.0, Act::Watch)])),
            (hm(19.0, 0.0), 60.0, vec![home.step(-1.0, Act::Splice), home.step(1.0, Act::Watch)]),
            indoors(hm(21.0, 30.0)),
        ],
    )]
}
