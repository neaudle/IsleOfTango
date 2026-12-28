// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A paddle left where a boat was last pulled out of the tarn. It lies
//! along the keel of Tove's skiff on the green.

use super::*;

pub(super) const TAG: &str = "tarn-paddle";

/// Where a boat was last pulled out of the tarn.
pub(super) fn thing(world: &World) -> Item {
    on(world, ItemKind::Paddle, PADDLE_AT.x, PADDLE_AT.y, 0.9)
}

pub(super) fn errand(world: &World, thing: usize) -> Errand {
    let rest = laid(world, ItemKind::Paddle, tove::beside_skiff(world, -0.95, 0.2));
    let (keel, out) = tove::keel(world);
    find(
        TOVE,
        thing,
        "a paddle",
        "Mirror Tarn",
        [
            "A wooden paddle on the shore of the tarn, the blade worn pale. There is a streak of old red paint on the shaft. Somebody had a boat up here once.",
            "",
            "Tove's. It lies along the keel of her skiff on the green: the last time that boat was in the water was up at the tarn.",
        ],
        rest,
        keel,
        rest.xz() + out * 0.8,
    )
}
