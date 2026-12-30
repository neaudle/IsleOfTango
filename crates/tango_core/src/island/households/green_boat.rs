// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Eskil has been about to put his dinghy back in the water for three
//! summers.

use super::*;

pub(super) fn household(world: &World) -> Vec<Resident> {
    let home = Home::named(world, "Green Boat");
    vec![home.person(
        "Eskil",
        "is nearly ready to launch his dinghy",
        build(Kind::Bear, 2.3, 1.2, 0.05, 0.75, [0x8d8f93, 0xd8d8d4, 0x4d4f54, 0x8d8f93, 0x2c5a4a, 0x6a5a42], Extra::Cap(0xd0b060))
            .with_face(face(0x3a6a9a, Marking::Plain, 0x6c6e72, Hair::Bare, -0.2, 0.0, false))
            .wearing(Cut::Overalls, 0xd0b060),
        vec![
            (hm(9.0, 10.0), 45.0, home.chores(&[Look::Dinghy, Look::DryRack])),
            (hm(12.0, 20.0), 60.0, vec![(jetty(2626.4, 2506.4), "comparing boats with Tove")]),
            (hm(13.0, 50.0), 45.0, home.chores(&[Look::Dinghy])),
            // The dinghy can wait another afternoon, if there is a hot bath.
            bath(world, hm(15.0, 0.0), 0),
            (hm(18.0, 20.0), 60.0, vec![(jetty(2641.6, 2566.5), "watching the light go")]),
            indoors(hm(19.0, 50.0)),
        ],
    )]
}
