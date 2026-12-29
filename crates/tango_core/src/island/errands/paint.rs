// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The tin of paint Tove's skiff is waiting on.

use super::*;

pub(super) const TAG: &str = "hull-paint";

/// It came in on the last boat and lies in the depot yard.
pub(super) fn thing(world: &World) -> Item {
    on(world, ItemKind::Parcel, 2590.9, 2375.4, 1.2)
}

pub(super) fn errand(world: &World, thing: usize) -> Errand {
    let paint_box = crate_top(world, Vec2::new(2639.4, 2455.4));
    Errand {
        sign: Some(["DEPOT", "THE GREEN"]),
        ..parcel(
            TOVE,
            thing,
            "hull paint",
            "on the green beside the jetty road",
            [
                "Her skiff is rubbed down to bare wood and waiting on paint. The tin came in on the last boat.",
                "Painting the skiff, bow to stern, now the paint has reached her.",
                "The skiff on the green is red from bow to stern.",
            ],
            paint_box,
            paint_box.xz() + Vec2::new(-0.85, 0.0),
            150.0,
        )
    }
}
