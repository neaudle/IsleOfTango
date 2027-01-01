// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Fresh water above the sea.

use tango_core::glam::Vec2;
use tango_core::island::{self, tagged};
use tango_core::rover::Controls;
use tango_core::tide::RANGE;
use tango_core::world::{Surface, World};

#[test]
fn a_lake_is_full_and_has_a_shore_all_round_whatever_the_tide_does() {
    for world in [crate::test_island::new_world(), World::new(7)] {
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

#[test]
fn the_rally_motor_starts_by_the_lid() {
    let game = crate::new_game();
    let motor = &game.items[tagged(&game.items, "rally-motor").unwrap()];
    let lid = game.world.places[game.world.place_named(island::LID).unwrap()].pos;
    assert!(Vec2::new(motor.pos.x, motor.pos.z).distance(lid) < 12.0);
}
