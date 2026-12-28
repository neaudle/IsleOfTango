// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A net float thrown up on the black sand. It goes with Ibuki's gear on
//! the jetty.

use super::*;

pub(super) const TAG: &str = "net-float";

/// Where the sea left it.
pub(super) fn thing(world: &World) -> Item {
    on(world, ItemKind::Float, FLOAT_AT.x, FLOAT_AT.y, 0.7)
}

pub(super) fn errand(world: &World, thing: usize) -> Errand {
    let rest = laid(world, ItemKind::Float, Vec2::new(2641.25, 2563.35));
    find(
        IBUKI,
        thing,
        "a glass net float",
        "Cinder Strand",
        [
            "Green glass in a rope sling, thrown up on the black sand. It came off somebody's gear. Anyone who fishes this water would know whose.",
            "",
            "Ibuki's. It went out with a net two winters back and he had stopped looking. It sits with his gear at the end of Saltgrass Jetty.",
        ],
        rest,
        0.6,
        rest.xz() + Vec2::new(0.85, 0.0),
    )
}
