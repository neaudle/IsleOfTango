// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The lamp off the old signal mast. It stands on Maro's crate in the yard.

use super::*;

pub(super) const TAG: &str = "signal-lamp";

/// Where it came down off the old signal mast.
pub(super) fn thing(world: &World) -> Item {
    on(world, ItemKind::Lamp, LAMP_AT.x, LAMP_AT.y, 2.2)
}

pub(super) fn errand(world: &World, thing: usize) -> Errand {
    let rest = crate_top(world, Vec2::new(2589.5, 2374.5)) + Vec3::Y * (ItemKind::Lamp.build().0.y - ItemKind::Parcel.build().0.y);
    find(
        MARO,
        thing,
        "an old signal lamp",
        "Lantern Point",
        [
            "Brass, with the glass still whole, lying at the foot of the old signal mast. It is depot issue: there is a stores number stamped under the handle.",
            "",
            "Maro had it down in the stores book as lost with the mast. It stands on his crate in the depot yard, and he lights it when the day goes.",
        ],
        rest,
        0.5,
        rest.xz() + Vec2::new(0.0, 1.05),
    )
}
