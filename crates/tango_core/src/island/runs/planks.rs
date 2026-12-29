// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Sawn planks from Stavewick, over the pass to the depot. As long as the
//! rover is, and heavy: they ride on a wagon, or on a rack by somebody who
//! takes the bends as if they were up there with them.

use super::*;

pub(super) fn route(world: &World) -> Route {
    let kind = ItemKind::Planks;
    let (east, down) = stavewick::PLANKS;
    Route {
        tag: "planks",
        kind,
        empty_kg: 1.2,
        from: TORGNY,
        to: MARO,
        out: spot(world, kind, stavewick::yard(east, down), stavewick::yard(east + 1.0, down)),
        into: spot(world, kind, Vec2::new(2604.4, 2388.7), Vec2::new(2603.4, 2388.6)),
        days: 3.0,
        store: 0.2,
        needs: None,
        load: "sawn planks",
        pick: "tied up outside the mill in Stavewick, over the pass",
        drop: "in the depot yard",
        icons: [Icon::Peak, Icon::Timber, Icon::Depot],
        sign: ["STAVEWICK", "DEPOT"],
        use_line: "They go on the rack in the yard. Half the fences on the Bay Road grew by the Long Sound.",
    }
}
