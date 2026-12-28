// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The part the Windy Saddle relay has gone dark for want of.

use super::*;

pub(super) const TAG: &str = "relay-part";

pub(super) fn errand(world: &World, thing: usize) -> Errand {
    let relay_box = crate_top(world, Vec2::new(2845.0, 1657.7));
    parcel(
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
