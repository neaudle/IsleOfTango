// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What there is for sale (`game/stores.rs`): parts off the last freighter.

use super::*;

pub(super) fn things(_: &World) -> Vec<Item> {
    [
        (ItemKind::HaulMotors, "kit-motors"),
        (ItemKind::TyrePump, "kit-pump"),
        (ItemKind::AirGauge, "kit-gauge"),
        (ItemKind::RearDrive, "kit-rear"),
        (ItemKind::ManualBox, "kit-manual"),
        (ItemKind::AutoBox, "kit-auto"),
        (ItemKind::FieldControl, "kit-field"),
        (ItemKind::Generator, "kit-generator"),
        (ItemKind::RaceControl, "kit-race"),
        (ItemKind::Washer, "kit-washer"),
        (ItemKind::ToolBin, "kit-bin"),
        // Comes in the bin (`game/bin.rs`).
        (ItemKind::Hammer, "hammer"),
        (ItemKind::SurveyOsd, "kit-survey"),
    ]
    .map(|(kind, tag)| crate::island::in_stores(kind).tagged(tag))
    .into()
}
