// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What there is for sale (`game/stores.rs`): parts off the last freighter,
//! side by side on the counter in the depot's workshop. The heavy ones, for
//! hauling, are at the works across the water. The spanners reach them from
//! anywhere on its floor.

use super::*;

pub(super) fn things(world: &World) -> Vec<Item> {
    vec![
        crate::island::on_counter(world, 1, ItemKind::HaulMotors, -0.5).tagged("kit-motors"),
        crate::island::on_counter(world, 0, ItemKind::Drone, -1.4).tagged("kit-drone"),
        crate::island::on_counter(world, 0, ItemKind::MeterBox, 1.05).tagged("kit-meters"),
        crate::island::on_counter(world, 0, ItemKind::RelayBox, 1.28).tagged("kit-relays"),
        crate::island::on_counter(world, 0, ItemKind::TyrePump, -0.32).tagged("kit-pump"),
        crate::island::on_counter(world, 0, ItemKind::AirGauge, 0.31).tagged("kit-gauge"),
        crate::island::on_counter(world, 0, ItemKind::RearDrive, 0.0).tagged("kit-rear"),
        crate::island::on_counter(world, 0, ItemKind::ManualBox, -0.60).tagged("kit-manual"),
        crate::island::on_counter(world, 0, ItemKind::AutoBox, -0.80).tagged("kit-auto"),
        crate::island::on_counter(world, 1, ItemKind::FieldControl, 0.4).tagged("kit-field"),
        crate::island::on_counter(world, 1, ItemKind::Generator, 1.0).tagged("kit-generator"),
        crate::island::on_counter(world, 0, ItemKind::RaceControl, 0.76).tagged("kit-race"),
    ]
}
