// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The other island: getting there, and getting about on it.

use crate::shared_island;
use tango_core::glam::Vec2;
use tango_core::island::{START, sound};

fn place(name: &str) -> Vec2 {
    let world = shared_island();
    world.places[world.place_named(name).unwrap()].pos
}

/// The starting resident positions and absence of a road across the sound.
#[test]
fn nobody_has_any_business_on_the_other_island() {
    let game = crate::new_game();
    let far: Vec<&str> = game.people.iter().filter(|p| (p.pos.z > sound::SHORE) != (p.door.y > sound::SHORE)).map(|p| p.name).collect();
    assert!(far.is_empty(), "{far:?}");
    assert_eq!(game.world.route(START, place(sound::LANDING)).len(), 1, "a way by road over the sound");
}
