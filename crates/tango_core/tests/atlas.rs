// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What gets written on the map, by the driver and on the way.

use crate::{new_game, shared_island};
use super::save::resume;
use tango_core::game::Game;
use tango_core::game::save::snapshot;
use tango_core::glam::Vec2;
use tango_core::island::{self, spill};

fn place(game: &Game, name: &str) -> Vec2 {
    game.world.places[game.world.place_named(name).unwrap()].pos
}

#[test]
fn names_are_learned_from_signposts_and_by_going_there() {
    let mut game = new_game();
    assert!(game.atlas.knows("Saltgrass Depot") && !game.atlas.knows(island::KETTLE_LAKE));
    let world = shared_island();
    let lake = world.place_named(island::KETTLE_LAKE).unwrap();
    let post = world.signs.iter().find(|s| s.fingers.iter().any(|f| f.place == lake)).unwrap();
    game.place_rover(post.pos + Vec2::X * 3.0, 0.0);
    game.atlas.look(&game.world, &game.rover);
    assert!(game.atlas.knows(island::KETTLE_LAKE) && !game.atlas.knows(spill::THE_WARM));
    game.place_rover(place(&game, spill::THE_WARM) + Vec2::X * 14.0, 0.0);
    game.atlas.look(&game.world, &game.rover);
    assert!(game.atlas.knows(spill::THE_WARM));
}

/// Whichever of them the driver comes to first.
#[test]
fn a_stop_is_rubbed_out_on_arrival_and_the_rest_are_saved() {
    let mut game = new_game();
    let (yard, far) = (island::START + Vec2::Y * 5.0, place(&game, island::WRACK_SANDS));
    game.atlas.stops = vec![far, yard];
    let again = resume(&snapshot(&game).unwrap()).unwrap();
    assert_eq!(again.atlas, game.atlas);
    game.atlas.look(&game.world, &game.rover);
    assert_eq!(game.atlas.stops, [far]);
}
