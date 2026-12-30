// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Parts for the rover (`rover/parts.rs`): what it comes with, already on it,
//! what there is to find (`island::FINDS`) and what there is to be had for
//! something else (`swaps`).

use super::*;
use crate::island::{FINDS, START};

pub(super) fn things(world: &World) -> Vec<Item> {
    let own = [(ItemKind::RoadTyres, "road-tyres"), (ItemKind::StockMotor, "stock-motor"), (ItemKind::StockSprings, "stock-springs"), (ItemKind::StepBoards, "step-boards")];
    let on_it = own.map(|(kind, tag)| {
        let mut it = on(world, kind, START.x, START.y, 0.0).tagged(tag);
        (it.fitted, it.carried) = (true, true);
        it
    });
    let found = FINDS.iter().map(|f| {
        let at = f.lies();
        on(world, f.kind, at.x, at.y, f.yaw).tagged(f.tag)
    });
    on_it.into_iter().chain(found).chain(crate::swaps::on_offer(world)).collect()
}
