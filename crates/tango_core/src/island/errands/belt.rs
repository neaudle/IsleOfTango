// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The belt for the carding engine in the Ramsfold wool shed.

use super::*;

pub(super) const TAG: &str = "drive-belt";

/// It lies in the depot yard, a parcel for across the water.
pub(super) fn thing(world: &World) -> Item {
    on(world, ItemKind::Parcel, 2592.6, 2374.4, 2.6)
}

pub(super) fn errand(world: &World, thing: usize) -> Errand {
    let fleece_box = bram::fleece_box(world);
    Errand {
        sign: Some(["DEPOT", "RAMSFOLD"]),
        ..parcel(
            BRAM,
            thing,
            "a drive belt",
            "at the wool shed in Ramsfold, across the Narrows",
            [
                "The carding engine in the Ramsfold wool shed has stood idle since its belt went, and the clip is piling up. The belt is in the yard. The ferry goes from the slip at the end of the Narrows Road.",
                "Fitting the new belt to the carding engine.",
                "The carding engine at Ramsfold is turning again. You can hear it from the road.",
            ],
            fleece_box,
            fleece_box.xz() - FOLD_ALONG * 0.9,
            80.0,
        )
    }
}
