// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Carded wool from Ramsfold for the depot, once Bram's engine runs again.

use super::*;

pub(super) fn route(world: &World) -> Route {
    let kind = ItemKind::WoolSack;
    let at = bram::fleece_box(world).xz() - FOLD_SOUTH * 1.2;
    Route {
        tag: "wool-sack",
        kind,
        empty_kg: 0.3,
        from: BRAM,
        to: MARO,
        out: spot(world, kind, at, at - FOLD_ALONG * 0.9),
        into: spot(world, kind, Vec2::new(2604.3, 2386.2), Vec2::new(2603.4, 2386.1)),
        days: 2.0,
        store: 0.0,
        needs: Some(BELT_ERRAND),
        load: "carded wool",
        pick: "by the wool shed door in Ramsfold, across the Narrows",
        drop: "in the depot yard",
        icons: [Icon::Sheep, Icon::Wool, Icon::Depot],
        sign: ["RAMSFOLD", "DEPOT"],
        use_line: "It fills the bin in the yard, and people take what they mean to knit.",
    }
}
