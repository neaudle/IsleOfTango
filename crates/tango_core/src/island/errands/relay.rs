// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The part the Windy Saddle relay has gone dark for want of.

use super::*;

pub(super) const TAG: &str = "relay-part";

/// It lies in the depot yard until somebody takes it up the hill.
pub(super) fn thing(world: &World) -> Item {
    on(world, ItemKind::Parcel, 2591.1, 2373.2, 0.2)
}

pub(super) fn errand(world: &World, thing: usize) -> Errand {
    let relay_box = crate_top(world, Vec2::new(2845.0, 1657.7));
    Errand {
        sign: Some(["DEPOT", "SADDLE"]),
        ..parcel(
            RENN,
            thing,
            "a relay part",
            "at the top of the Saddle Road",
            [
                "The Windy Saddle relay has gone dark for want of one part. It is a long climb with a parcel on the rack.",
                "Fitting the new part to the relay.",
                "The relay on the saddle is running again: its lamp is blinking.",
            ],
            relay_box,
            relay_box.xz() + Vec2::new(0.0, -0.85),
            70.0,
        )
    }
}
