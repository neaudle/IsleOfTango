// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Ibuki's catch, split and salted, for the drying rack in the depot yard.

use super::*;

pub(super) fn route(world: &World) -> Route {
    let kind = ItemKind::FishBox;
    Route {
        tag: "fish-box",
        kind,
        empty_kg: 0.9,
        from: IBUKI,
        to: MARO,
        out: spot(world, kind, Vec2::new(2641.7, 2560.3), Vec2::new(2642.6, 2560.3)),
        into: spot(world, kind, Vec2::new(2604.4, 2384.6), Vec2::new(2603.6, 2384.0)),
        days: 1.6,
        store: 0.15,
        needs: None,
        load: "split cod",
        pick: "packed at the end of Saltgrass Jetty",
        drop: "in the depot yard",
        icons: [Icon::Jetty, Icon::Fish, Icon::Depot],
        sign: ["JETTY", "DEPOT"],
        use_line: "It is hung on the rack in the yard, and the whole Bay Road helps itself.",
    }
}
