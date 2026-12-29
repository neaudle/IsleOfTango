// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the depot has for sale (`game/stores.rs`): parts off the last
//! freighter, side by side on the counter in the workshop. The spanners reach
//! them from anywhere on its floor.

use super::*;

pub(super) fn things(world: &World) -> Vec<Item> {
    vec![
        crate::island::on_counter(world, ItemKind::HaulMotors, -1.05).tagged("kit-motors"),
        crate::island::on_counter(world, ItemKind::Drone, -1.4).tagged("kit-drone"),
        crate::island::on_counter(world, ItemKind::MeterBox, 1.05).tagged("kit-meters"),
        crate::island::on_counter(world, ItemKind::RelayBox, 1.28).tagged("kit-relays"),
        crate::island::on_counter(world, ItemKind::TyrePump, -0.32).tagged("kit-pump"),
        crate::island::on_counter(world, ItemKind::AirGauge, 0.31).tagged("kit-gauge"),
        crate::island::on_counter(world, ItemKind::RearDrive, 0.0).tagged("kit-rear"),
        crate::island::on_counter(world, ItemKind::ManualBox, -0.60).tagged("kit-manual"),
        crate::island::on_counter(world, ItemKind::AutoBox, -0.80).tagged("kit-auto"),
        crate::island::on_counter(world, ItemKind::FieldControl, 0.55).tagged("kit-field"),
        crate::island::on_counter(world, ItemKind::RaceControl, 0.76).tagged("kit-race"),
    ]
}
