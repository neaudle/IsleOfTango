// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Flour for Milla's ovens in Stavewick, where nothing grows but trees.

use super::*;

pub(super) fn route(world: &World) -> Route {
    let kind = ItemKind::FlourTub;
    let (east, down) = stavewick::BIN;
    Route {
        tag: "flour-tub",
        kind,
        empty_kg: 0.8,
        from: MARO,
        to: MILLA,
        out: spot(world, kind, Vec2::new(2590.4, 2368.2), Vec2::new(2591.3, 2368.2)),
        into: spot(world, kind, stavewick::yard(east - 0.9, down + 0.3), stavewick::yard(east - 1.8, down + 0.3)),
        days: 2.5,
        store: 0.25,
        needs: None,
        load: "flour",
        pick: "set out by the depot wall",
        drop: "at the bakehouse in Stavewick, over the pass",
        icons: [Icon::Depot, Icon::Loaf, Icon::Peak],
        sign: ["DEPOT", "STAVEWICK"],
        use_line: "It goes in the bin by the bakehouse door. While there is any, the whole yard smells of bread and not of resin.",
    }
}
