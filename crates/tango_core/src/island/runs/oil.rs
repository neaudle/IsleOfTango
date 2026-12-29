// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Oil for the light on Tern Holm. While there is some, it burns from dusk
//! to daylight and in fog, and the whole bay has the good of it. The way
//! there is only a way at low water.

use super::*;
use crate::island::{LIGHT, VIGDIS};

pub(super) fn route(world: &World) -> Route {
    let kind = ItemKind::OilDrum;
    let foot = LIGHT + Vec2::new(2.3, -1.9);
    Route {
        tag: "oil-drum",
        kind,
        empty_kg: 0.9,
        from: MARO,
        to: VIGDIS,
        out: spot(world, kind, Vec2::new(2590.3, 2369.4), Vec2::new(2591.2, 2369.4)),
        into: spot(world, kind, foot, foot - Vec2::Y * 0.85),
        days: 3.0,
        store: 0.0,
        needs: None,
        load: "lamp oil",
        pick: "set out by the depot wall",
        drop: "on Tern Holm, over the sands at low water",
        icons: [Icon::Depot, Icon::Lamp, Icon::Light],
        sign: ["DEPOT", "TERN HOLM"],
        use_line: "The light on the holm burns it. A dark tower at night means it is out.",
    }
}
