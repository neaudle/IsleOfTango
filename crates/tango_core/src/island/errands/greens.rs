// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The crate of greens for the depot. Nobody there asked for it; it is
//! simply what the Lamp Rooms send over when somebody is going that way.

use super::*;

pub(super) const TAG: &str = "lamp-room-greens";

/// Left for collection outside the Lamp Rooms.
pub(super) fn thing(world: &World) -> Item {
    on(world, ItemKind::Greens, GREENS_AT.x, GREENS_AT.y, 0.2)
}

pub(super) fn errand(world: &World, thing: usize) -> Errand {
    let rest = laid(world, ItemKind::Greens, Vec2::new(2587.9, 2378.3));
    Errand {
        known: false,
        sender: Some(KAEDE),
        bench_yaw: 0.4,
        ..parcel(
            MARO,
            thing,
            "a crate of greens",
            "Saltgrass Depot",
            [
                "Lettuce and pea shoots from the Lamp Rooms, packed in damp moss. DEPOT is chalked on the slats. They will not thank you for a rough crossing.",
                "",
                "The greens from the Lamp Rooms reached the depot. Maro shares them out along the Bay Road.",
            ],
            rest,
            rest.xz() + Vec2::new(0.0, 0.95),
            0.0,
        )
    }
}
