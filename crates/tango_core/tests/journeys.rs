// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Planning a drive on the map, and what gets written on it on the way.

use crate::{new_game, shared_island};
use tango_core::atlas::pennants;
use tango_core::cargo::ItemKind;
use tango_core::game::Game;
use tango_core::game::save::{resume, snapshot};
use tango_core::glam::{Vec2, Vec3Swizzles};
use tango_core::island::{self, lamp, nab, spill};
use tango_core::journey::{Journey, Snag};
use tango_core::rover::Controls;

fn place(game: &Game, name: &str) -> Vec2 {
    game.world.places[game.world.place_named(name).unwrap()].pos
}

#[test]
fn the_way_to_the_shoulder_goes_by_road_and_climbs_what_the_hill_does() {
    let game = new_game();
    let top = place(&game, island::SHOULDER);
    let way = Journey::through(&game.world, &[island::START, top]);
    assert!(way.metres > island::START.distance(top));
    let rough = way.steps.iter().filter(|s| !s.road).count();
    assert!(rough < 8, "{rough} steps of it off the road");
    let rise = game.world.height(top.x, top.y) - game.world.height(island::START.x, island::START.y);
    assert!(way.up >= rise - 1.0 && way.up < rise * 1.6, "{} up for {rise}", way.up);
    assert!(way.snags().is_empty(), "a made road has none: {:?}", way.snags());
    assert!(way.steps.windows(2).all(|w| w[1].along > w[0].along && w[0].at.distance(w[1].at) < 4.1), "no gaps in it");
}

#[test]
fn the_map_says_what_is_in_the_way() {
    let game = new_game();
    let strand = Journey::through(&game.world, &[island::START, place(&game, lamp::LAMP)]).snags();
    assert!(strand.iter().any(|s| matches!(s.1, Snag::Tide(h) if h > -1.6)), "{strand:?}");
    let ford = Journey::through(&game.world, &[spill::FORD + Vec2::X * 40.0, spill::FORD - Vec2::X * 40.0]).snags();
    assert!(ford.iter().any(|s| matches!(s.1, Snag::Ford(d) if (0.06..0.6).contains(&d))), "{ford:?}");
}

#[test]
fn there_and_back_again_is_the_same_trouble() {
    let game = new_game();
    let (nab, lamp) = (place(&game, nab::NAB), place(&game, lamp::LAMP));
    let snags = Journey::through(&game.world, &[island::START, nab, lamp, island::START]).snags();
    let count = |sort: fn(&Snag) -> bool| snags.iter().filter(|s| sort(&s.1)).count();
    assert_eq!(count(|s| matches!(s, Snag::Bridge(_))), 1, "{snags:?}");
    assert_eq!(count(|s| matches!(s, Snag::Tide(_))), 1, "{snags:?}");
}

/// The boards somebody lays are on the map as well.
#[test]
fn a_mended_bridge_is_a_way_across() {
    let mut game = new_game();
    let there = place(&game, nab::NAB);
    let bridge = |game: &Game| Journey::through(&game.world, &[island::START, there]).snags().into_iter().map(|s| s.1).find(|s| matches!(s, Snag::Bridge(_)));
    assert_eq!(bridge(&game), Some(Snag::Bridge(9)));
    let places = game.works.iter().find(|w| w.by.is_empty()).unwrap().places.clone();
    let boards: Vec<usize> = (0..game.items.len()).filter(|&i| game.items[i].kind == ItemKind::Plank && !game.items[i].carried).collect();
    for (n, (put, i)) in places.iter().zip(boards).enumerate() {
        game.items[i].stand(put.at, put.lie);
        game.items[i].carried = true;
        if n == 3 {
            game.tick(&Controls::default(), 0.2);
            assert_eq!(bridge(&game), Some(Snag::Bridge(5)));
        }
    }
    game.tick(&Controls::default(), 0.2);
    assert_eq!(bridge(&game), None);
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

#[test]
fn a_stop_is_rubbed_out_on_arrival_and_the_rest_are_saved() {
    let mut game = new_game();
    let (yard, far) = (island::START + Vec2::Y * 5.0, place(&game, island::WRACK_SANDS));
    game.atlas.stops = vec![yard, far];
    let again = resume(&snapshot(&game).unwrap()).unwrap();
    assert_eq!(again.atlas, game.atlas);
    game.atlas.look(&game.world, &game.rover);
    assert_eq!(game.atlas.stops, [far]);
}
