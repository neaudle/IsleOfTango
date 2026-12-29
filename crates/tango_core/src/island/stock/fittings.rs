// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a new driver builds the rover out of (`kit.rs`), laid out on the
//! depot workshop's floor either side of the frame: what it needs to run
//! nearest, then the crane and what goes on the lid and the nose. The
//! pennants to choose from are on the counter. Clear of the way to the door.
//! In a game that begins with them on the rover they are not lying here.

use super::*;

pub(super) fn things(world: &World) -> Vec<Item> {
    let floor = |kind, x: f32, z: f32, turn: f32| crate::island::on_floor(world, kind, glam::Vec2::new(x, z), turn);
    let counter = |kind, along: f32| crate::island::on_counter(world, 0, kind, along);
    vec![
        floor(ItemKind::FrontAxle, -0.95, 0.42, 0.0).tagged("kit-front"),
        floor(ItemKind::BackAxle, -0.95, -0.42, 0.0).tagged("kit-back"),
        floor(ItemKind::MainDrive, 0.85, -0.42, 0.0).tagged("kit-drive"),
        floor(ItemKind::MainPack, 0.85, 0.1, 0.4).tagged("kit-battery"),
        floor(ItemKind::Crane, 0.95, 0.62, 0.15).tagged("kit-crane"),
        floor(ItemKind::LidRack, 1.35, -0.3, 0.0).tagged("kit-rack"),
        floor(ItemKind::NoseScreen, -0.9, 1.0, -0.3).tagged("kit-screen"),
        floor(ItemKind::LampBar, 0.95, 1.15, 0.1).tagged("kit-lamps"),
        counter(ItemKind::Pennant, -0.55).tagged("pennant-orange"),
        counter(ItemKind::Pennant, 0.5).tagged("pennant-blue"),
        counter(ItemKind::Pennant, 1.5).tagged("pennant-yellow"),
    ]
}
