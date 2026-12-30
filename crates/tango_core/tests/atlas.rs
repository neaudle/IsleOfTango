// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What gets written on the map, by the driver and on the way.

use crate::{new_game, shared_island};
use tango_core::atlas::pennants;
use tango_core::game::Game;
use tango_core::game::save::{resume, snapshot};
use tango_core::glam::{Vec2, Vec3Swizzles};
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

#[test]
fn a_pennant_goes_on_the_map_when_it_comes_in_sight() {
    let mut game = new_game();
    let all: Vec<_> = pennants(&game.world).collect();
    // The one by the tyres, up at the Shoulder.
    let tyres = Vec2::new(2941.6, 2276.8);
    let top = *all.iter().min_by(|a, b| a.xz().distance(tyres).total_cmp(&b.xz().distance(tyres))).unwrap();
    let mut seen_from = |off: Vec2| {
        game.place_rover(top.xz() + off, 0.0);
        for _ in 0..all.len() {
            game.atlas.look(&game.world, &game.rover);
        }
        game.atlas.sighted(&game.world).into_iter().find(|s| s.0 == top).map(|s| s.1)
    };
    assert_eq!(seen_from(Vec2::new(0.0, 700.0)), None);
    assert_eq!(seen_from(Vec2::new(-24.0, -6.0)), Some(false));
    assert_eq!(seen_from(Vec2::new(-4.0, 0.0)), Some(true));
    assert_eq!(seen_from(Vec2::new(0.0, 700.0)), Some(true), "it stays written down");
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
