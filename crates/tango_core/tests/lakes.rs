// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Fresh water above the sea, and the way up past it.

use tango_core::cargo::ItemKind;
use tango_core::game::{Driver, Game};
use tango_core::glam::Vec2;
use tango_core::island::{self, tagged};
use tango_core::rover::Controls;
use tango_core::tide::RANGE;
use tango_core::world::{Surface, World};

#[test]
fn a_lake_is_full_and_has_a_shore_all_round_whatever_the_tide_does() {
    for world in [crate::shared_island().apart(), World::new(7)] {
        world.set_tide(-RANGE);
        assert!(!world.lakes.is_empty());
        for lake in &world.lakes {
            let middle = world.ground(lake.centre.x, lake.centre.y);
            assert_eq!((middle.water, middle.surface), (Some(lake.level), Surface::Water));
            for k in 0..180 {
                let p = lake.centre + Vec2::from_angle(k as f32 * 0.035) * (lake.reach() - 0.5);
                // Unless a stream is what runs out of it.
                let out = world.river_at(p.x, p.y).is_some();
                assert!(out || world.height(p.x, p.y) > lake.level + 0.2, "it runs out at {p}");
            }
        }
    }
}

#[test]
fn a_rover_floats_in_a_lake() {
    let mut game = crate::new_game();
    let lake = game.world.lakes[0];
    game.place_rover(lake.centre, 0.0);
    for _ in 0..60 * 20 {
        game.tick(&Controls::default(), 1.0 / 60.0);
    }
    assert!((game.rover.pos.y - lake.level).abs() < 0.6, "{} in a lake at {}", game.rover.pos, lake.level);
}

/// Everybody can see the top of the island from the lake. The snow on the way
/// there is what the tyres by the Shoulder are for.
#[test]
fn the_snow_on_the_rim_stops_road_tyres_and_not_lugged_ones() {
    let rim = [(2090, 1669), (2053, 1640), (2036, 1632), (2012, 1605), (1990, 1575), (1976, 1500), (1974, 1430), (1982, 1370), (2006, 1305), (2046, 1258), (2100, 1230), (2150, 1215), (2190, 1215)];
    let near_the_top = |parts: &[ItemKind]| {
        let way: Vec<Vec2> = rim.iter().map(|&(x, z)| Vec2::new(x as f32, z as f32)).collect();
        let top = way[way.len() - 1];
        let mut game = Game::in_world(crate::shared_island(), way[0], -0.9);
        for kind in parts {
            let i = game.items.iter().position(|it| it.kind == *kind).unwrap();
            game.fit(i);
        }
        let mut driver = Driver::along(way, 7.0);
        for _ in 0..60 * 150 {
            let input = driver.controls(&game.rover);
            game.tick(&input, 1.0 / 60.0);
        }
        Vec2::new(game.rover.pos.x, game.rover.pos.z).distance(top)
    };
    assert!(near_the_top(&[]) > 350.0, "road tyres got up it");
    assert!(near_the_top(&[ItemKind::BushTyres, ItemKind::LongSprings]) < 25.0, "bush tyres did not");
    // And there is something there for whoever does.
    let game = crate::new_game();
    let motor = &game.items[tagged(&game.items, "rally-motor").unwrap()];
    let lid = game.world.places[game.world.place_named(island::LID).unwrap()].pos;
    assert!(Vec2::new(motor.pos.x, motor.pos.z).distance(lid) < 12.0);
}
