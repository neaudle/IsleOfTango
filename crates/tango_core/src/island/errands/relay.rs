// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The part the Windy Saddle relay has gone dark for want of.

use super::*;
use crate::people::{Act, Spot};

pub(super) const TAG: &str = "relay-part";

/// It lies in the depot yard until somebody takes it up the hill.
pub(super) fn thing(world: &World) -> Item {
    on(world, ItemKind::Parcel, 2591.1, 2373.2, 0.2)
}

pub(super) fn errand(world: &World, thing: usize) -> Errand {
    let relay_box = crate_top(world, Vec2::new(2845.0, 1657.7));
    // The walk down from the mast takes nearly three island hours.
    let door = Spot { at: Vec2::new(2808.5, 2058.4), face: 3.05, act: Act::Stand };
    Errand {
        sign: Some(["DEPOT", "HALFWAY"]),
        collection: Some((door, 9.0 * 60.0..13.0 * 60.0)),
        ..parcel(
            RENN,
            thing,
            "a relay part",
            "at Halfway Hut on the Saddle Road",
            [
                "The relay on Windy Saddle has gone dark. I'll meet you by the hut and take the part the rest of the way. If I'm still coming down, leave it by the door.",
                "Fitting the new part to the relay.",
                "The relay on the saddle is running again: its lamp is blinking.",
            ],
            relay_box,
            relay_box.xz() + Vec2::new(0.0, -0.85),
            70.0,
        )
    }
}
