// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The part the Tango TV dish has gone dark for want of. Renn is up there
//! with it and does the job on the spot, so whoever brings the part sees the
//! lamp come on, and finds a picture on the set in the village on the way back.

use super::*;
use crate::island::{DISH, DISH_BOX};
use crate::people::{Act, Spot, heading_to};

pub(super) const TAG: &str = "relay-part";

/// It lies in the depot yard until somebody takes it up the hill.
pub(super) fn thing(world: &World) -> Item {
    on(world, ItemKind::Parcel, 2591.1, 2373.2, 0.2)
}

pub(super) fn errand(world: &World, thing: usize) -> Errand {
    let top = crate_top(world, DISH_BOX);
    let foot = Vec2::new(2944.7, 2277.9);
    Errand {
        sign: Some(["DEPOT", "TANGO TV"]),
        // However long the drive takes: Renn does not leave a dead dish.
        collection: Some((Spot { at: foot, face: heading_to(DISH - foot), act: Act::Tinker }, 0.0..1440.0)),
        ..parcel(
            RENN,
            thing,
            "a relay part",
            "by the Tango TV dish on the Saddle Road",
            [
                "Tango TV is off the air. The dish needs a new part, and I'm not leaving it until it has one. Any hour will do.",
                "Fitting the new part to the dish.",
                "Tango TV is back on the air. See for yourself on the set in the depot yard.",
            ],
            top,
            top.xz() + Vec2::new(0.0, -0.85),
            14.0,
        )
    }
}
