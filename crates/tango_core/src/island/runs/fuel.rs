// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Stove fuel for Renn, up at the saddle. While there is some, there is
//! smoke from the bunker.

use super::*;

pub(super) fn route(world: &World) -> Route {
    let kind = ItemKind::FuelCan;
    Route {
        tag: "fuel-can",
        kind,
        empty_kg: 0.8,
        from: MARO,
        to: RENN,
        out: spot(world, kind, Vec2::new(2590.0, 2371.9), Vec2::new(2590.9, 2371.9)),
        into: spot(world, kind, Vec2::new(2843.4, 1652.0), Vec2::new(2844.3, 1652.2)),
        days: 2.5,
        store: 0.0,
        // There is nobody at the bunker while Renn is down at the dish.
        needs: Some(crate::island::RELAY_ERRAND),
        load: "stove fuel",
        pick: "set out by the depot wall",
        drop: "at the top of the Saddle Road",
        icons: [Icon::Depot, Icon::Flame, Icon::Mast],
        sign: ["DEPOT", "SADDLE"],
        use_line: "The stove in the bunker on Windy Saddle burns it. No smoke up there means it is out.",
    }
}
