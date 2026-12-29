// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Sheep nuts for the trough by Sorrel's pen, over on the low island.

use super::*;

pub(super) fn route(world: &World) -> Route {
    let kind = ItemKind::FeedSack;
    let at = PEN + FOLD_SOUTH * (PEN_HALF.y + 1.35) - FOLD_ALONG * 4.4;
    Route {
        tag: "feed-sack",
        kind,
        empty_kg: 0.4,
        from: MARO,
        to: SORREL,
        out: spot(world, kind, Vec2::new(2590.1, 2370.6), Vec2::new(2591.0, 2370.6)),
        into: spot(world, kind, at, at + FOLD_SOUTH * 0.9),
        days: 3.0,
        store: 0.1,
        needs: None,
        load: "sheep nuts",
        pick: "set out by the depot wall",
        drop: "at the sheep pen in Ramsfold, across the Narrows",
        icons: [Icon::Depot, Icon::Grain, Icon::Sheep],
        sign: ["DEPOT", "RAMSFOLD"],
        use_line: "It goes in the trough along the pen fence.",
    }
}
