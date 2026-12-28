// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What comes off the player's rover (`kit.rs`): the lid rack, the nose
//! screen, the lamp bar and three pennants to choose from, laid out in the
//! depot yard a few metres ahead of where the cooler starts. In a game
//! that begins with them on the rover they are not lying here.

use super::*;

pub(super) fn things(world: &World) -> Vec<Item> {
    vec![
        on(world, ItemKind::LidRack, 2598.2, 2374.9, 2.6).tagged("kit-rack"),
        // Every rover starts with its crane on. This is only where it is
        // brought back to if it is ever lost off one.
        on(world, ItemKind::Crane, 2597.6, 2375.4, 2.6).tagged("kit-crane"),
        on(world, ItemKind::NoseScreen,2598.8, 2374.55, 2.6).tagged("kit-screen"),
        on(world, ItemKind::LampBar, 2599.4, 2374.2, 1.03).tagged("kit-lamps"),
        on(world, ItemKind::Pennant, 2598.7, 2375.8, 2.6).tagged("pennant-orange"),
        on(world, ItemKind::Pennant, 2599.1, 2375.55, 2.6).tagged("pennant-blue"),
        on(world, ItemKind::Pennant, 2599.5, 2375.3, 2.6).tagged("pennant-yellow"),
    ]
}
